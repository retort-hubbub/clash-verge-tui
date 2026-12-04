//! Streams adapter for TUI effects.

use super::Executor;
use cvt_core::mihomo::stream::{Event as StreamEvent, Options, Selection, Stream};
use cvt_tui::row::{ConnectionRow, LogRow};
use cvt_tui::{Data, Event, EventSink};
use std::sync::Arc;
use std::sync::atomic::Ordering;

impl Executor {
    // ---------------------------------------------------------- live stream

    /// Start the live stream, once.
    ///
    /// Traffic, memory, logs and connections arrive through a stream session,
    /// so this starts on the first refresh and is then left alone: starting it
    /// again on every tick would open a new WebSocket every refresh interval.
    pub(super) fn start_streaming(&self, sink: &EventSink) {
        if self.starting.load(Ordering::SeqCst) {
            return;
        }
        let (level, selection, endpoint) = self.with_service(|service| {
            let level = *self
                .stream_log_level
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            (
                level.unwrap_or_else(|| service.settings().ui.log_level),
                Selection::from(service.settings().stream),
                service
                    .core_status()
                    .is_running()
                    .then(|| service.supervisor().controller_endpoint())
                    .flatten(),
            )
        });
        let Some(endpoint) = endpoint else {
            // Not worth a status line: the interface works without a running
            // core, it simply has nothing live to show.
            tracing::debug!("no core endpoint yet, so no live stream");
            return;
        };
        if self.streaming.swap(true, Ordering::SeqCst) {
            return;
        }

        let sink = sink.clone();
        let streaming = Arc::clone(&self.streaming);
        let stream_epoch = Arc::clone(&self.stream_epoch);
        let epoch = stream_epoch.load(Ordering::SeqCst);
        let service = Arc::clone(&self.service);
        tokio::spawn(async move {
            let options = Options::new(selection).with_log_level(level);

            let mut stream = match Stream::spawn(endpoint.clone(), options) {
                Ok(stream) => stream,
                Err(error) => {
                    let _ = sink.send(Event::Failed(error.to_string()));
                    streaming.store(false, Ordering::SeqCst);
                    return;
                }
            };
            let mut ownership = tokio::time::interval(std::time::Duration::from_millis(500));
            loop {
                let event = tokio::select! {
                    _ = ownership.tick() => {
                        if stream_epoch.load(Ordering::SeqCst) != epoch {
                            break;
                        }
                        let active = match service.try_lock() {
                            Ok(guard) => {
                                guard.supervisor().controller_endpoint().as_ref() == Some(&endpoint)
                            }
                            Err(std::sync::TryLockError::Poisoned(error)) => {
                                error.into_inner().supervisor().controller_endpoint().as_ref()
                                    == Some(&endpoint)
                            }
                            Err(std::sync::TryLockError::WouldBlock) => true,
                        };
                        if !active {
                            break;
                        }
                        continue;
                    }
                    event = stream.recv() => match event {
                        Some(event) => event,
                        None => break,
                    },
                };
                let event = match event {
                    StreamEvent::Traffic(traffic) => Event::Data(Data::Traffic(traffic)),
                    StreamEvent::Memory(memory) => Event::Data(Data::Memory(memory.inuse)),
                    StreamEvent::Log(log) => Event::Data(Data::Log(LogRow::from_event(&log))),
                    StreamEvent::Connections(response) => {
                        let rows = response
                            .connections
                            .unwrap_or_default()
                            .iter()
                            .map(ConnectionRow::from_connection)
                            .collect();
                        Event::Data(Data::Connections(rows))
                    }
                    StreamEvent::Dropped { count } => {
                        Event::Data(Data::Notice(format!("{count} events dropped")))
                    }
                    StreamEvent::Opened { .. } | StreamEvent::Closed { .. } => continue,
                };
                // A closed sink means the interface is gone; transient backpressure
                // drops individual frames instead of tearing down the WebSocket.
                if !sink.send(event) && sink.is_closed() {
                    break;
                }
            }
            streaming.store(false, Ordering::SeqCst);
        });
    }
}
