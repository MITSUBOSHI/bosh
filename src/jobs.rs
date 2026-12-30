use crate::{shell::Shell, syntax::Result, system};
#[derive(Clone)]
pub struct Job {
    pub group: i32,
    pub pids: Vec<i32>,
    pub stopped: bool,
}
impl Shell {
    pub fn wait_foreground(&mut self, job: Job) -> i32 {
        let original = system::current_group();
        system::foreground(job.group);
        let mut code = 0;
        let mut pending = Vec::new();
        for pid in job.pids {
            if let Some((status, stopped)) = system::wait_state(pid, false) {
                if !self.pipefail || status != 0 {
                    code = status;
                }
                if stopped {
                    pending.push(pid);
                }
            }
        }
        system::foreground(original);
        if !pending.is_empty() {
            diagnostic!("bosh: job stopped [{}]", self.jobs.len() + 1);
            self.jobs.push(Job {
                group: job.group,
                pids: pending,
                stopped: true,
            });
        }
        code
    }
    pub fn job_control(&mut self, args: &[String]) -> Result<i32> {
        if args[0] == "jobs" {
            for (i, job) in self.jobs.iter().enumerate() {
                outputln!(
                    "[{}] {} {}",
                    i + 1,
                    job.group,
                    if job.stopped { "stopped" } else { "running" }
                );
            }
            return Ok(0);
        }
        let index = if let Some(id) = args.get(1) {
            id.trim_start_matches('%')
                .parse::<usize>()
                .ok()
                .and_then(|i| i.checked_sub(1))
                .ok_or("invalid job ID")?
        } else {
            self.jobs.len().checked_sub(1).ok_or("no current job")?
        };
        if index >= self.jobs.len() {
            return Err("unknown job ID".into());
        }
        if args[0] == "bg" {
            self.jobs[index].stopped = false;
            system::resume_group(self.jobs[index].group);
            Ok(0)
        } else {
            let job = self.jobs.remove(index);
            system::foreground(job.group);
            system::resume_group(job.group);
            Ok(self.wait_foreground(job))
        }
    }
    pub fn reap_jobs(&mut self) {
        self.jobs.retain_mut(|job| {
            job.pids.retain(|pid| match system::wait_state(*pid, true) {
                Some((_, false)) => false,
                Some((_, true)) => {
                    job.stopped = true;
                    true
                }
                None => true,
            });
            !job.pids.is_empty()
        });
    }
}
