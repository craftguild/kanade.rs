use indicatif::{ProgressBar, ProgressStyle};
use kanade_nr_eval::{Result, generate::Progress};
use std::time::Duration;

pub(crate) struct GenerationProgress {
    bar: ProgressBar,
    spinner: ProgressStyle,
    rendering: ProgressStyle,
    interactive: bool,
    in_render: bool,
}

impl GenerationProgress {
    pub fn new() -> Result<Self> {
        let bar = ProgressBar::new_spinner();
        let interactive = !bar.is_hidden();
        Ok(Self {
            bar,
            spinner: ProgressStyle::with_template("{spinner} {msg} [{elapsed_precise}]")?
                .tick_chars("|/-\\ "),
            rendering: ProgressStyle::with_template(
                "{msg} [{wide_bar}] {percent:>3}% [{elapsed_precise}, ETA {eta_precise}]",
            )?
            .progress_chars("=>-"),
            interactive,
            in_render: false,
        })
    }

    pub fn update(&mut self, event: Progress) {
        match event {
            Progress::Decoding => self.phase("1/4 Decoding source"),
            Progress::Preparing => self.phase("2/4 Synthesizing RF and channel effects"),
            Progress::Rendering { completed, total } => {
                if !self.in_render {
                    self.bar.disable_steady_tick();
                    self.bar.set_style(self.rendering.clone());
                    self.message("3/4 Rendering I/Q and NR OFF audio");
                    self.bar.set_length(total);
                    self.bar.reset_elapsed();
                    self.in_render = true;
                }
                self.bar.set_position(completed);
            }
            Progress::Writing => self.phase("4/4 Writing output"),
        }
    }

    fn message(&self, message: &'static str) {
        self.bar.set_message(message);
        if !self.interactive {
            eprintln!("generate: {message}");
        }
    }

    fn phase(&self, message: &'static str) {
        self.bar.set_style(self.spinner.clone());
        self.message(message);
        self.bar.unset_length();
        self.bar.reset_elapsed();
        if self.interactive {
            self.bar.enable_steady_tick(Duration::from_millis(100));
        }
    }
}

impl Drop for GenerationProgress {
    fn drop(&mut self) {
        self.bar.disable_steady_tick();
        self.bar.finish_and_clear();
    }
}
