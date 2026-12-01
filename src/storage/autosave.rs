use std::{
    io,
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use crate::StudyTarget;

use super::TargetStorage;

enum Command {
    Edit(StudyTarget, Instant),
    Finish(Sender<io::Result<()>>),
    Stop,
}

/// Debounced saves on one worker thread. Schedule after successful study edits,
/// poll [`Self::try_result`] for status, and call [`Self::shutdown`] on exit.
/// Dropping also flushes and joins the worker, but cannot report errors.
pub struct Autosave<S> {
    edits: Sender<Command>,
    results: Receiver<io::Result<()>>,
    worker: Option<JoinHandle<io::Result<S>>>,
}

impl<S: TargetStorage + Send + 'static> Autosave<S> {
    pub fn start(storage: S, delay: Duration) -> io::Result<Self> {
        let (edits, commands) = mpsc::channel();
        let (outcomes, results) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("study-autosave".into())
            .spawn(move || run(storage, delay, commands, outcomes))?;
        Ok(Self {
            edits,
            results,
            worker: Some(worker),
        })
    }

    /// Queue an owned snapshot without filesystem I/O or waiting for saves.
    pub fn schedule(&self, target: &StudyTarget) -> io::Result<()> {
        self.edits
            .send(Command::Edit(target.clone(), Instant::now()))
            .map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "autosave worker stopped"))
    }

    /// Poll the next completed automatic save. A failed snapshot is retained;
    /// scheduling another snapshot or shutting down allows a retry.
    pub fn try_result(&self) -> Option<io::Result<()>> {
        self.results.try_recv().ok()
    }

    /// Request a final save without blocking. On success the worker exits; on
    /// failure it retains the pending snapshot and can accept edits or retry.
    /// Do not schedule edits until the request has completed with an error.
    pub fn request_finish(&self) -> io::Result<Receiver<io::Result<()>>> {
        let (reply, result) = mpsc::channel();
        self.edits
            .send(Command::Finish(reply))
            .map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "autosave worker stopped"))?;
        Ok(result)
    }

    /// Flush the latest pending snapshot without waiting for its debounce delay.
    /// Returns the backend after success, or the final save error.
    pub fn shutdown(mut self) -> io::Result<S> {
        self.stop().expect("worker is still owned")
    }
}

impl<S> Autosave<S> {
    fn stop(&mut self) -> Option<io::Result<S>> {
        let worker = self.worker.take()?;
        let _ = self.edits.send(Command::Stop);
        Some(
            worker
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("autosave worker panicked"))),
        )
    }
}

impl<S> Drop for Autosave<S> {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

fn run<S: TargetStorage>(
    mut storage: S,
    delay: Duration,
    commands: Receiver<Command>,
    outcomes: Sender<io::Result<()>>,
) -> io::Result<S> {
    let mut pending = None;
    let mut edited_at: Option<Instant> = None;
    loop {
        let command = match edited_at {
            Some(edited) => match commands.recv_timeout(delay.saturating_sub(edited.elapsed())) {
                Ok(command) => Some(command),
                Err(RecvTimeoutError::Disconnected) => None,
                Err(RecvTimeoutError::Timeout) => {
                    let _ = outcomes.send(save_pending(&mut storage, &mut pending));
                    edited_at = None;
                    continue;
                }
            },
            None => commands.recv().ok(),
        };
        match command {
            Some(Command::Edit(snapshot, timestamp)) => {
                pending = Some(snapshot);
                edited_at = Some(timestamp);
            }
            Some(Command::Finish(reply)) => {
                let result = save_pending(&mut storage, &mut pending);
                let saved = result.is_ok();
                let _ = reply.send(result);
                if saved {
                    return Ok(storage);
                }
                edited_at = None;
            }
            Some(Command::Stop) | None => {
                save_pending(&mut storage, &mut pending)?;
                return Ok(storage);
            }
        }
    }
}

fn save_pending(
    storage: &mut impl TargetStorage,
    pending: &mut Option<StudyTarget>,
) -> io::Result<()> {
    if let Some(snapshot) = pending {
        storage.save(snapshot)?;
        *pending = None;
    }
    Ok(())
}
