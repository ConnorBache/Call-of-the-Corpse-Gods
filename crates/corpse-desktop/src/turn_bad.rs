//! A local, opt-out-free diagnostic for committed slow turns. Never sends data.
use corpse_core::{Command, Run, replay::ReplayRecord};
use std::{io, path::{Path, PathBuf}, sync::mpsc, thread, time::{Duration, SystemTime, UNIX_EPOCH}};

const THRESHOLD: Duration = Duration::from_millis(100);

struct Sample {
    elapsed: Duration,
    engine: Duration,
    threshold: Duration,
    before: Run,
    after: Run,
    command: Command,
}

pub(crate) struct Recorder {
    threshold:Duration,
    queue: Option<mpsc::Sender<Sample>>,
    writer: Option<thread::JoinHandle<()>>,
}

impl Recorder {
    pub(crate) fn start(save_path: &Path) -> Option<Self> {
        let directory = save_path.parent().unwrap_or_else(||Path::new("")).join("Turn bad");
        let (queue, pending) = mpsc::channel();
        let writer = thread::Builder::new().name("turn-bad-writer".into()).spawn(move || {
            for capture in pending {
                if let Err(e) = write_capture(&directory,capture) { eprintln!("Turn bad: {e}"); }
            }
        }).ok()?;
        Some(Self {threshold:THRESHOLD,queue:Some(queue),writer:Some(writer)})
    }

    // Ordinary turns make no additional snapshot and do no filesystem work.
    // Rare slow turns hand existing pre-state and a shared snapshot to a writer.
    pub(crate) fn capture(&self, elapsed:Duration, engine:Duration, before:Run, after:&Run, command:&Command) {
        if elapsed < self.threshold {return;}
        if let Some(queue)=&self.queue {
            let _=queue.send(Sample {elapsed, engine, threshold:self.threshold, before, after:after.clone(), command:command.clone()});
        }
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.queue.take(); // Drain all queued reports on a normal quit.
        if let Some(writer)=self.writer.take() { let _=writer.join(); }
    }
}

fn capture_dir(root:&Path, before:&Run)->io::Result<PathBuf>{
    std::fs::create_dir_all(root)?;
    let time=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
    for n in 0.. {
        let candidate=root.join(format!("{time}-floor-{:.0}-turn-{:.0}-{}-{n}",before.depth,before.tick,std::process::id()));
        match std::fs::create_dir(&candidate) {
            Ok(())=>return Ok(candidate),
            Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>continue,
            Err(e)=>return Err(e),
        }
    }
    unreachable!()
}

fn write_capture(root:&Path, s:Sample)->Result<(),String>{
    let folder=capture_dir(root,&s.before).map_err(|e|e.to_string())?;
    let saved_before=corpse_core::storage::serialize(&s.before).map_err(|e|e.to_string())
        .and_then(|raw|crate::session_store::atomic_write(&folder.join("before.json"),raw.as_bytes()));
    let replay=if corpse_core::debug_floor::state(&s.after).is_some() {
        Err("Debug-floor sessions need the included before.json checkpoint.".to_string())
    } else {
        ReplayRecord::try_from_run(&s.after).map_err(|e|e.to_string()).and_then(|mut record|{
            record.saved_at=crate::session_store::utc_now().into();
            let bytes=serde_json::to_vec(&record).map_err(|e|e.to_string())?;
            crate::session_store::atomic_write(&folder.join("replay.json"),&bytes)
        })
    };
    let report=serde_json::json!({
        "format":"corpse-turn-bad-v1",
        "recordedAt":crate::session_store::utc_now(),
        "gameVersion":env!("CARGO_PKG_VERSION"),
        "platform":std::env::consts::OS,
        "simulationRevision":s.after.simulation_revision.as_ref(),
        "elapsedMs":s.elapsed.as_secs_f64()*1000.,
        "engineAndSetupMs":s.engine.as_secs_f64()*1000.,
        "thresholdMs":s.threshold.as_millis(),
        "before":{"floor":s.before.depth,"turn":s.before.tick,"replayCommands":s.before.replay.len()},
        "after":{"floor":s.after.depth,"turn":s.after.tick,"replayCommands":s.after.replay.len()},
        "command":s.command,
        "replayError":replay.err(),
        "checkpointError":saved_before.err(),
    });
    let bytes=serde_json::to_vec_pretty(&report).map_err(|e|e.to_string())?;
    crate::session_store::atomic_write(&folder.join("turn.json"),&bytes)
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn slow_turn_writes_replay_and_exact_before_state_without_overwrites(){
        let root=std::env::temp_dir().join(format!("corpse-turn-bad-{}",std::process::id()));
        let _=std::fs::remove_dir_all(&root);
        let mut engine=crate::new_run("turn-bad-test","Avatar").unwrap();
        let before=engine.run.clone();
        let command=Command::Wait;
        assert!(engine.dispatch(&command).unwrap().took_turn);
        {
            let recorder=Recorder::start(&root.join("native-save.json")).unwrap();
            recorder.capture(Duration::from_millis(99),Duration::from_millis(90),before.clone(),&engine.run,&command);
            assert!(!root.exists(),"ordinary turns must not create diagnostic files");
            for elapsed in [100,275] {
                recorder.capture(Duration::from_millis(elapsed),Duration::from_millis(98),before.clone(),&engine.run,&command);
            }
        }
        let dirs=std::fs::read_dir(root.join("Turn bad")).unwrap().collect::<Result<Vec<_>,_>>().unwrap();
        assert_eq!(dirs.len(),2);
        for d in dirs {
            let report:serde_json::Value=serde_json::from_slice(&std::fs::read(d.path().join("turn.json")).unwrap()).unwrap();
            assert_eq!(report["before"]["turn"],before.tick);
            assert_eq!(report["after"]["turn"],engine.run.tick);
            assert_eq!(report["before"]["replayCommands"],before.replay.len());
            assert_eq!(report["command"],serde_json::to_value(&command).unwrap());
            let pre=corpse_core::storage::deserialize(&std::fs::read_to_string(d.path().join("before.json")).unwrap()).unwrap();
            let mut retry=corpse_core::temporal::Engine::new(pre).unwrap();
            assert!(retry.dispatch(&command).unwrap().took_turn);
            assert_eq!(retry.run.tick,engine.run.tick);
            let replay:ReplayRecord=serde_json::from_slice(&std::fs::read(d.path().join("replay.json")).unwrap()).unwrap();
            assert_eq!(replay.commands.last().map(serde_json::to_value).transpose().unwrap(),Some(serde_json::to_value(&command).unwrap()));
            let mut replay=corpse_core::replay::ReplaySession::create(replay,true).unwrap();
            while replay.step().unwrap() {}
            assert_eq!(replay.engine.run.tick,engine.run.tick);
        }
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn live_dispatch_queues_exact_slow_turn_record(){
        let root=std::env::temp_dir().join(format!("corpse-turn-bad-live-{}",std::process::id()));
        let _=std::fs::remove_dir_all(&root);
        let mut engine=crate::new_run("turn-bad-live-test","Avatar").unwrap();
        let turn=engine.run.tick;
        {
            let mut recorder=Recorder::start(&root.join("native-save.json")).unwrap();
            recorder.threshold=Duration::ZERO; // Deterministic test of the production hook.
            let mut effects=crate::effects::Effects::default();
            effects.turn_bad=Some(recorder);
            assert!(crate::dispatch(&mut engine,&mut effects,0.,&Command::Wait).unwrap().took_turn);
        }
        let mut dirs=std::fs::read_dir(root.join("Turn bad")).unwrap();
        let report:serde_json::Value=serde_json::from_slice(&std::fs::read(dirs.next().unwrap().unwrap().path().join("turn.json")).unwrap()).unwrap();
        assert!(dirs.next().is_none());
        assert_eq!(report["before"]["turn"],turn);
        assert_eq!(report["after"]["turn"],engine.run.tick);
        assert!(report["elapsedMs"].as_f64().unwrap()>=report["engineAndSetupMs"].as_f64().unwrap());
        std::fs::remove_dir_all(root).unwrap();
    }
}
