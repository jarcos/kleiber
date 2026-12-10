use crate::application::ports::Notifier;

/// Desktop/system notification sink supplied by the UI shell (e.g. macOS notifications).
pub type NotificationSink = Box<dyn Fn(&str, &str) + Send + Sync>;

/// Adapts a plain callback (wired at the composition root) into the `Notifier` port.
pub struct CallbackNotifier {
    sink: NotificationSink,
}

impl CallbackNotifier {
    pub fn new(sink: NotificationSink) -> Self {
        Self { sink }
    }
}

impl Notifier for CallbackNotifier {
    fn notify(&self, title: &str, message: &str, _priority: &str) -> Result<bool, String> {
        (self.sink)(title, message);
        Ok(true)
    }
}

/// Sends every notification to all channels (macOS + ntfy); succeeds if any channel delivered.
pub struct FanoutNotifier<'a> {
    channels: Vec<&'a dyn Notifier>,
}

impl<'a> FanoutNotifier<'a> {
    pub fn new(channels: Vec<&'a dyn Notifier>) -> Self {
        Self { channels }
    }
}

impl Notifier for FanoutNotifier<'_> {
    fn notify(&self, title: &str, message: &str, priority: &str) -> Result<bool, String> {
        let mut delivered = false;
        let mut errors = Vec::new();
        for channel in &self.channels {
            match channel.notify(title, message, priority) {
                Ok(sent) => delivered |= sent,
                Err(err) => errors.push(err),
            }
        }
        if delivered || errors.is_empty() {
            Ok(delivered)
        } else {
            Err(errors.join("; "))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    struct Fixed(Result<bool, String>);
    impl Notifier for Fixed {
        fn notify(&self, _: &str, _: &str, _: &str) -> Result<bool, String> {
            self.0.clone()
        }
    }

    #[test]
    fn callback_notifier_forwards_title_and_message() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = seen.clone();
        let notifier = CallbackNotifier::new(Box::new(move |title, message| {
            sink.lock().unwrap().push(format!("{title}|{message}"));
        }));
        assert!(notifier.notify("Kleiber", "Needs input", "high").unwrap());
        assert_eq!(seen.lock().unwrap().as_slice(), &["Kleiber|Needs input"]);
    }

    #[test]
    fn fanout_delivers_to_every_channel_and_reports_total_failure_only() {
        let ok = Fixed(Ok(true));
        let off = Fixed(Ok(false));
        let broken = Fixed(Err("ntfy unreachable".into()));
        assert!(FanoutNotifier::new(vec![&broken, &ok])
            .notify("t", "m", "high")
            .unwrap());
        assert!(!FanoutNotifier::new(vec![&off])
            .notify("t", "m", "high")
            .unwrap());
        assert!(!FanoutNotifier::new(vec![])
            .notify("t", "m", "high")
            .unwrap());
        assert_eq!(
            FanoutNotifier::new(vec![&broken, &off]).notify("t", "m", "high"),
            Err("ntfy unreachable".into())
        );
    }
}
