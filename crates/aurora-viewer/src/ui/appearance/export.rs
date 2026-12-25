//! The appearance XML export: its native dialog and its atomic write run on a
//! worker, like the settings' export.
use super::*;
use std::{
    path::PathBuf,
    sync::mpsc::{Receiver, TryRecvError},
};

enum Outcome {
    Saved(PathBuf),
    Failed(String),
    Cancelled,
}

struct Job {
    scope: (Uuid, Uuid),
    receiver: Receiver<Outcome>,
}

#[derive(Default)]
pub(crate) struct State {
    job: Option<Job>,
}

fn scope(world: &World) -> (Uuid, Uuid) {
    (world.agent_id, world.inventory.root)
}

impl State {
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    pub fn export_appearance(&mut self, ctx: &egui::Context, world: &World) {
        if self.busy() {
            return;
        }
        let Some(snapshot) = crate::world::appearance_xml::Snapshot::own(world) else {
            return;
        };
        self.spawn(ctx, world, move || {
            let Some(path) = rfd::FileDialog::new()
                .set_title(aurora_i18n::tr!("appearance-xml-export"))
                .add_filter(aurora_i18n::tr!("appearance-xml-file-type"), &["xml"])
                .set_file_name("appearance.xml")
                .save_file()
            else {
                return Outcome::Cancelled;
            };
            match snapshot.write(&path) {
                Ok(()) => Outcome::Saved(path),
                Err(reason) => {
                    log::warn!("appearance XML export failed: {reason}");
                    Outcome::Failed(aurora_i18n::tr!("appearance-xml-export-failed").into())
                }
            }
        });
    }

    fn spawn(&mut self, ctx: &egui::Context, world: &World, work: impl FnOnce() -> Outcome + Send + 'static) {
        let (sender, receiver) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        self.job = Some(Job {
            scope: scope(world),
            receiver,
        });
        if let Err(e) = std::thread::Builder::new().name("aurora-appearance-file".into()).spawn(move || {
            let _ = sender.send(work());
            ctx.request_repaint();
        }) {
            log::warn!("cannot start appearance file worker: {e}");
        }
    }

    pub fn poll(&mut self, world: &mut World) {
        let Some(job) = &self.job else {
            return;
        };
        if job.scope != scope(world) {
            self.job = None;
            return;
        }
        let outcome = match job.receiver.try_recv() {
            Ok(outcome) => outcome,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Outcome::Failed(aurora_i18n::tr!("appearance-xml-export-failed").into()),
        };
        self.job = None;
        let (kind, text) = match outcome {
            Outcome::Saved(path) => (
                crate::world::notifications::Kind::Info,
                aurora_i18n::tr!("appearance-xml-saved", file = path.display().to_string()),
            ),
            Outcome::Failed(reason) => (crate::world::notifications::Kind::Alert, reason),
            Outcome::Cancelled => return,
        };
        world.notifications.push(
            kind,
            aurora_i18n::tr!("appearance-xml-export"),
            text,
            crate::world::notifications::Data::None,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appearance_xml_jobs_handle_cancel_failure_success_and_account_changes() {
        let mut world = World::new(std::sync::Arc::new(crate::scene::avatar::AvatarLibrary::load()));
        world.agent_id = Uuid::from_u128(1);
        for outcome in [
            Outcome::Cancelled,
            Outcome::Failed("failure".into()),
            Outcome::Saved("appearance.xml".into()),
        ] {
            let told = !matches!(outcome, Outcome::Cancelled);
            let (sender, receiver) = std::sync::mpsc::channel();
            assert!(sender.send(outcome).is_ok());
            let mut state = State {
                job: Some(Job {
                    scope: scope(&world),
                    receiver,
                }),
            };
            let before = world.notifications.list.len();
            state.poll(&mut world);
            assert!(!state.busy());
            assert_eq!(world.notifications.list.len(), before + usize::from(told));
            if told {
                assert_eq!(
                    world.notifications.list.last().expect("a notice").title,
                    aurora_i18n::tr!("appearance-xml-export")
                );
            }
        }
        let (sender, receiver) = std::sync::mpsc::channel();
        let mut state = State {
            job: Some(Job {
                scope: scope(&world),
                receiver,
            }),
        };
        world.agent_id = Uuid::from_u128(2);
        assert!(sender.send(Outcome::Saved("appearance.xml".into())).is_ok());
        let count = world.notifications.list.len();
        state.poll(&mut world);
        assert_eq!(world.notifications.list.len(), count, "another account is told nothing");
        assert!(!state.busy());
    }
}
