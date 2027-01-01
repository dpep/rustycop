//! `EnforcedStyle` and options like it: RuboCop's `ConfigurableEnforcedStyle`.

use crate::plugin::{ConfigError, CopConfig, Cx, Value};

/// The style that config chose, and the others.
///
/// Where the Ruby calls one of the `..._style_detected` methods, call the one of that
/// name here: a todo file then sets the style that all the code has.
#[derive(Clone, Debug)]
pub struct EnforcedStyle<S> {
    option: &'static str,
    chosen: (&'static str, S),
    styles: Vec<(&'static str, S)>,
}

impl<S: Copy + PartialEq> EnforcedStyle<S> {
    /// The choice made by `EnforcedStyle`, of those the cop has.
    ///
    /// # Errors
    /// On a style that isn't among them, or none.
    pub fn new(config: &CopConfig, styles: &[(&'static str, S)]) -> Result<Self, ConfigError> {
        Self::of(config, "EnforcedStyle", styles)
    }

    /// The same for an option with another name: RuboCop's `style_parameter_name`.
    ///
    /// # Errors
    /// On a style that isn't among them, or none.
    pub fn of(
        config: &CopConfig,
        option: &'static str,
        styles: &[(&'static str, S)],
    ) -> Result<Self, ConfigError> {
        let Some(Value::Str(chosen) | Value::Symbol(chosen)) = config.get(option) else {
            return Err(ConfigError(format!("{option} is not set")));
        };
        match styles.iter().find(|(name, _)| name == chosen) {
            Some(&chosen) => Ok(Self {
                option,
                chosen,
                styles: styles.to_vec(),
            }),
            None => {
                let names: Vec<&str> = styles.iter().map(|(name, _)| *name).collect();
                let names = names.join(", ");
                let error = format!("{option}: {chosen} is not one of {names}");
                Err(ConfigError(error))
            }
        }
    }

    pub fn chosen(&self) -> S {
        self.chosen.1
    }

    #[inline]
    pub fn correct_style_detected(&self, cx: &mut Cx<'_>) {
        cx.style_detected(self.option, &[self.chosen.0]);
    }

    /// # Panics
    /// Unless there are two styles, as in RuboCop.
    pub fn opposite_style_detected(&self, cx: &mut Cx<'_>) {
        assert!(self.styles.len() == 2, "only two styles have an opposite");
        let other = self.styles.iter().find(|(name, _)| *name != self.chosen.0);
        cx.style_detected(self.option, &[other.expect("one of two").0]);
    }

    pub fn unexpected_style_detected(&self, style: S, cx: &mut Cx<'_>) {
        self.ambiguous_style_detected(&[style], cx);
    }

    /// The code fits several styles, in the Ruby's order, or none of them.
    pub fn ambiguous_style_detected(&self, fits: &[S], cx: &mut Cx<'_>) {
        let name = |fit: &S| {
            let style = self.styles.iter().find(|(_, style)| style == fit);
            style.expect("one of the cop's styles").0
        };
        let names: Vec<&str> = fits.iter().map(name).collect();
        cx.style_detected(self.option, &names);
    }
}
