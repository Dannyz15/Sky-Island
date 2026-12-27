//! Thin blocking helpers over zbus 6's async API so Linux watchers stay plain thread code.

use std::future::{Future, poll_fn};
use std::num::NonZeroUsize;
use std::pin::{Pin, pin};
use std::task::{Context, Poll};
use std::time::Duration;

use futures_util::{Stream, StreamExt};
use zbus::connection::Builder;
use zbus::fdo::DBusProxy;
use zbus::message::Type;
use zbus::names::BusName;
use zbus::proxy::CacheProperties;
use zbus::{Connection, MatchRule, Message, MessageStream, Result};

/// Call a D-Bus method without naming `serde::Serialize` (which is not a direct dependency).
macro_rules! call_method {
    ($conn:expr, $dest:expr, $path:expr, $iface:expr, $method:expr, $body:expr $(,)?) => {
        ::zbus::block_on($conn.call_method($dest, $path, $iface, $method, $body))
    };
}

/// Call a D-Bus method while draining a `Drain` stream on the same connection.
macro_rules! call_method_draining {
    ($conn:expr, $drain:expr, $dest:expr, $path:expr, $iface:expr, $method:expr, $body:expr $(,)?) => {
        $crate::dbus::wait_draining($conn.call_method($dest, $path, $iface, $method, $body), $drain)
    };
}

pub(crate) use {call_method, call_method_draining};

/// Connect to the system bus without a call time limit.
pub(crate) fn system() -> Result<Connection> {
    zbus::block_on(Connection::system())
}

/// Connect to the session bus with an optional method-call time limit.
pub(crate) fn session(timeout: Option<Duration>) -> Result<Connection> {
    let mut builder = Builder::session();
    if let Some(timeout) = timeout {
        builder = builder.method_timeout(timeout);
    }
    zbus::block_on(builder.build())
}

/// Close a connection immediately, ending any streams still waiting on it.
pub(crate) fn close(conn: Connection) -> Result<()> {
    zbus::block_on(conn.close())
}

/// Ask the bus daemon whether `name` currently has an owner.
pub(crate) fn name_has_owner(conn: &Connection, name: &str) -> bool {
    let Ok(name) = BusName::try_from(name) else {
        return false;
    };
    zbus::block_on(async {
        let dbus = DBusProxy::builder(conn).cache_properties(CacheProperties::No).build().await.ok()?;
        dbus.name_has_owner(name).await.ok()
    })
    .unwrap_or(false)
}

/// Open an unfiltered message stream before adding match rules so no signal is lost in between.
pub(crate) fn stream(conn: &Connection) -> MessageStream {
    MessageStream::from(conn)
}

/// Register a signal match rule on `conn` and subscribe to it with a dedicated stream.
pub(crate) fn subscribe_rule(conn: &Connection, rule: MatchRule<'_>, max_queued: Option<NonZeroUsize>) -> Result<MessageStream> {
    zbus::block_on(MessageStream::for_match_rule(rule, conn, max_queued))
}

/// Wait for the next message on `stream`; returns `None` once the connection closes and the queue is empty.
pub(crate) fn next_message(stream: &mut MessageStream) -> Option<Result<Message>> {
    zbus::block_on(stream.next())
}

/// Keeps a `MessageStream` drained during synchronous method calls on the same connection.
///
/// zbus 6 blocks its socket reader when a stream's bounded queue fills up, so calling methods on the
/// same connection without polling that stream can deadlock waiting for a reply the reader cannot read.
pub(crate) struct Drain<'a> {
    stream: &'a mut MessageStream,
    signal: bool,
    pub(crate) ended: bool,
}

impl<'a> Drain<'a> {
    pub(crate) fn new(stream: &'a mut MessageStream) -> Self {
        Self { stream, signal: false, ended: false }
    }

    pub(crate) fn stream(&mut self) -> &mut MessageStream {
        self.stream
    }

    pub(crate) fn take_signal(&mut self) -> bool {
        std::mem::take(&mut self.signal)
    }
}

/// Add a match rule on the bus daemon while draining `drain` so queued signals cannot stall the reader.
pub(crate) fn add_match_rule(conn: &Connection, rule: MatchRule<'_>, drain: &mut Drain<'_>) -> Result<()> {
    call_method_draining!(conn, drain, Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "AddMatch", &rule).map(|_| ())
}

/// Drive `fut` to completion while draining `drain`'s stream so its queue never blocks the socket reader.
pub(crate) fn wait_draining<R>(fut: impl Future<Output = R>, drain: &mut Drain<'_>) -> R {
    zbus::block_on(async {
        let signal = &mut drain.signal;
        poll_with_drain(fut, drain.stream, &mut drain.ended, |item| match item {
            Ok(msg) => {
                if msg.message_type() == Type::Signal {
                    *signal = true;
                }
                true
            }
            Err(_) => false,
        })
        .await
    })
}

async fn poll_with_drain<F, S, R>(fut: F, stream: &mut S, ended: &mut bool, mut on_item: impl FnMut(S::Item) -> bool) -> R
where
    F: Future<Output = R>,
    S: Stream + Unpin,
{
    let mut fut = pin!(fut);
    poll_fn(|cx: &mut Context<'_>| {
        loop {
            // Check the call first so a ready reply returns without discarding later queued messages.
            if let Poll::Ready(out) = fut.as_mut().poll(cx) {
                return Poll::Ready(out);
            }
            if *ended {
                return Poll::Pending;
            }
            match Pin::new(&mut *stream).poll_next(cx) {
                Poll::Ready(Some(item)) => {
                    if !on_item(item) {
                        *ended = true;
                    }
                }
                Poll::Ready(None) => *ended = true,
                Poll::Pending => return Poll::Pending,
            }
        }
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::collections::VecDeque;
    use std::rc::Rc;

    struct QueueStream<T> {
        items: Rc<std::cell::RefCell<VecDeque<Option<T>>>>,
        polls: Rc<Cell<usize>>,
    }

    impl<T> Stream for QueueStream<T> {
        type Item = T;

        fn poll_next(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
            self.polls.set(self.polls.get() + 1);
            match self.items.borrow_mut().pop_front() {
                Some(Some(item)) => Poll::Ready(Some(item)),
                Some(None) => Poll::Ready(None),
                None => Poll::Pending,
            }
        }
    }

    #[test]
    fn poll_with_drain_empties_a_full_queue_so_the_reply_can_arrive() {
        let items = Rc::new(std::cell::RefCell::new((0..100).map(Some).collect::<VecDeque<_>>()));
        let polls = Rc::new(Cell::new(0));
        let mut stream = QueueStream { items: items.clone(), polls };
        let mut seen = Vec::new();
        let mut ended = false;

        let reply = zbus::block_on(poll_with_drain(poll_fn(|_| if items.borrow().is_empty() { Poll::Ready(42) } else { Poll::Pending }), &mut stream, &mut ended, |n| {
            seen.push(n);
            true
        }));

        assert_eq!(reply, 42);
        assert_eq!(seen.len(), 100);
        assert!(!ended);
    }

    #[test]
    fn poll_with_drain_stops_polling_after_an_error_or_end() {
        for stop_item in [Some(Err(())), None] {
            let items = Rc::new(std::cell::RefCell::new(VecDeque::from([Some(Ok(1)), stop_item, Some(Ok(2))])));
            let polls = Rc::new(Cell::new(0));
            let mut stream = QueueStream { items, polls: polls.clone() };
            let mut ended = false;
            let mut fut_polls = 0;
            let mut seen = Vec::new();

            let reply = zbus::block_on(poll_with_drain(
                poll_fn(|cx| {
                    fut_polls += 1;
                    if fut_polls >= 4 {
                        Poll::Ready("done")
                    } else {
                        cx.waker().wake_by_ref();
                        Poll::Pending
                    }
                }),
                &mut stream,
                &mut ended,
                |item| match item {
                    Ok(n) => {
                        seen.push(n);
                        true
                    }
                    Err(()) => false,
                },
            ));

            assert_eq!(reply, "done");
            assert!(ended);
            assert_eq!(seen, vec![1]);
            assert_eq!(polls.get(), 2, "stream must not be polled again after error or None");
        }
    }

    #[test]
    fn poll_with_drain_leaves_queued_items_when_reply_is_already_ready() {
        let items = Rc::new(std::cell::RefCell::new(VecDeque::from([Some(1), Some(2)])));
        let polls = Rc::new(Cell::new(0));
        let mut stream = QueueStream { items: items.clone(), polls: polls.clone() };
        let mut ended = false;

        let reply = zbus::block_on(poll_with_drain(std::future::ready("now"), &mut stream, &mut ended, |_| {
            panic!("should not drain when the future is already ready");
        }));

        assert_eq!(reply, "now");
        assert!(!ended);
        assert_eq!(polls.get(), 0);
        assert_eq!(items.borrow().len(), 2);
    }

    #[test]
    fn match_rules_build_and_report_deferred_errors() {
        let rule = MatchRule::builder()
            .msg_type(Type::Signal)
            .sender("org.freedesktop.GeoClue2")
            .path("/org/freedesktop/GeoClue2/Client/1")
            .interface("org.freedesktop.GeoClue2.Client")
            .member("LocationUpdated")
            .build()
            .unwrap();
        assert_eq!(rule.member().map(|m| m.as_str()), Some("LocationUpdated"));

        assert!(MatchRule::builder().sender("not a bus name").build().is_err());

        for r in [
            "type='signal',interface='org.freedesktop.DBus',member='NameOwnerChanged',arg0namespace='org.mpris.MediaPlayer2'",
            "type='signal',path='/org/mpris/MediaPlayer2',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged',arg0='org.mpris.MediaPlayer2.Player'",
            "type='signal',path='/org/mpris/MediaPlayer2',interface='org.mpris.MediaPlayer2.Player',member='Seeked'",
            "type='signal',sender='org.freedesktop.UPower',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged'",
            "type='signal',sender='org.freedesktop.NetworkManager',path='/org/freedesktop/NetworkManager',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged'",
            "type='signal',sender='org.freedesktop.NetworkManager',path='/org/freedesktop/NetworkManager',interface='org.freedesktop.NetworkManager',member='StateChanged'",
        ] {
            assert!(MatchRule::try_from(r).is_ok(), "rule failed to parse: {r}");
        }
    }
}
