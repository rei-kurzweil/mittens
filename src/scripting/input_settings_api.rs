use super::MittensHost;
use crate::engine::ecs::component::XrStickMode;
use crate::engine::ecs::system::{ExpressionStick, GrabMode, SeatButton, VoiceButton};
use crate::engine::user_input::HandModifier;
use crate::scripting::runtime_config::{MittensApi, MittensBinding};
use meow_meow_script as mms;

pub(crate) fn register(builder: &mut mms::RuntimeSpecBuilder<MittensBinding>) {
    use mms::{ValueSignature as Sig, ValueType as T};
    builder.namespace("InputSettings", |namespace| {
        namespace.namespace("xr", |xr| {
            xr.api(
                "stick_mode",
                Sig::new(vec![], T::String),
                MittensBinding::Api(MittensApi::InputXrStickModeGet),
            );
            xr.api(
                "set_stick_mode",
                Sig::new(vec![T::String], T::Null),
                MittensBinding::Api(MittensApi::InputXrStickModeSet),
            );
            // "stick", "grip" (while the right grip is held) or "off".
            xr.api(
                "expression_stick",
                Sig::new(vec![], T::String),
                MittensBinding::Api(MittensApi::InputExpressionStickGet),
            );
            xr.api(
                "set_expression_stick",
                Sig::new(vec![T::String], T::Null),
                MittensBinding::Api(MittensApi::InputExpressionStickSet),
            );
            // The right-hand button that gets in and out of seats: "b" or "a".
            xr.api(
                "seat_button",
                Sig::new(vec![], T::String),
                MittensBinding::Api(MittensApi::InputSeatButtonGet),
            );
            xr.api(
                "set_seat_button",
                Sig::new(vec![T::String], T::Null),
                MittensBinding::Api(MittensApi::InputSeatButtonSet),
            );
        });
        // The voice chat button: "mute" (voice activation; a press mutes or
        // unmutes) or "push_to_talk".
        namespace.namespace("voice", |voice| {
            voice.api(
                "button",
                Sig::new(vec![], T::String),
                MittensBinding::Api(MittensApi::InputVoiceButtonGet),
            );
            voice.api(
                "set_button",
                Sig::new(vec![T::String], T::Null),
                MittensBinding::Api(MittensApi::InputVoiceButtonSet),
            );
        });
        namespace.namespace("keyboard", |keyboard| {
            keyboard.api(
                "hand_modifier",
                Sig::new(vec![], T::String),
                MittensBinding::Api(MittensApi::InputHandModifierGet),
            );
            keyboard.api(
                "set_hand_modifier",
                Sig::new(vec![T::String], T::Null),
                MittensBinding::Api(MittensApi::InputHandModifierSet),
            );
        });
        // Picking up: "tools" (Grabbable.tool: guns, the gohei) or "objects"
        // (everything else that can be picked up), "hold" or "toggle".
        namespace.namespace("grab", |grab| {
            grab.api(
                "mode",
                Sig::new(vec![T::String], T::String),
                MittensBinding::Api(MittensApi::InputGrabModeGet),
            );
            grab.api(
                "set_mode",
                Sig::new(vec![T::String, T::String], T::Null),
                MittensBinding::Api(MittensApi::InputGrabModeSet),
            );
        });
    });
}

impl MittensHost<'_, '_> {
    pub(super) fn invoke_input_settings(
        &mut self,
        args: &[mms::TransportValue],
    ) -> Result<mms::HostResponse, mms::HostError> {
        use mms::{HostResponse as S, TransportValue as V};
        let settings = self.input_settings.as_deref_mut().ok_or_else(|| {
            mms::HostError::unavailable("InputSettings.xr", "input settings are unavailable")
        })?;
        match args {
            [] => Ok(S::Transport(V::String(
                settings.xr_stick_mode().as_str().into(),
            ))),
            [V::String(mode)] => {
                let mode = XrStickMode::parse(mode).ok_or_else(|| {
                    mms::HostError::failure(
                        "InputSettings.xr.set_stick_mode",
                        "expected \"default\", \"orbit\", \"strafe\", or \"turn\"",
                    )
                })?;
                settings.set_xr_stick_mode(mode, self.emit);
                Ok(S::Unit)
            }
            _ => Err(mms::HostError::failure(
                "InputSettings.xr",
                "expected a stick mode string",
            )),
        }
    }

    pub(super) fn invoke_hand_modifier(
        &mut self,
        args: &[mms::TransportValue],
    ) -> Result<mms::HostResponse, mms::HostError> {
        use mms::{HostResponse as S, TransportValue as V};
        let settings = self.input_settings.as_deref_mut().ok_or_else(|| {
            mms::HostError::unavailable("InputSettings.keyboard", "input settings are unavailable")
        })?;
        match args {
            [] => Ok(S::Transport(V::String(
                settings.hand_modifier().as_str().into(),
            ))),
            [V::String(name)] => {
                let modifier = HandModifier::parse(name).ok_or_else(|| {
                    mms::HostError::failure(
                        "InputSettings.keyboard.set_hand_modifier",
                        "expected \"ctrl\" or \"alt\"",
                    )
                })?;
                settings.set_hand_modifier(modifier, self.emit);
                Ok(S::Unit)
            }
            _ => Err(mms::HostError::failure(
                "InputSettings.keyboard",
                "expected a modifier string",
            )),
        }
    }

    pub(super) fn invoke_grab_mode(
        &mut self,
        args: &[mms::TransportValue],
    ) -> Result<mms::HostResponse, mms::HostError> {
        use mms::{HostResponse as S, TransportValue as V};
        let settings = self.input_settings.as_deref_mut().ok_or_else(|| {
            mms::HostError::unavailable("InputSettings.grab", "input settings are unavailable")
        })?;
        let kind = |name: &str| match name {
            "tools" => Ok(true),
            "objects" => Ok(false),
            _ => Err(mms::HostError::failure(
                "InputSettings.grab",
                "expected \"tools\" or \"objects\"",
            )),
        };
        match args {
            [V::String(name)] => Ok(S::Transport(V::String(
                settings.grab_mode(kind(name)?).as_str().into(),
            ))),
            [V::String(name), V::String(mode)] => {
                let tool = kind(name)?;
                let mode = GrabMode::parse(mode).ok_or_else(|| {
                    mms::HostError::failure(
                        "InputSettings.grab.set_mode",
                        "expected \"hold\" or \"toggle\"",
                    )
                })?;
                settings.set_grab_mode(tool, mode, self.emit);
                Ok(S::Unit)
            }
            _ => Err(mms::HostError::failure(
                "InputSettings.grab",
                "expected a kind and optionally a mode",
            )),
        }
    }

    pub(super) fn invoke_seat_button(
        &mut self,
        args: &[mms::TransportValue],
    ) -> Result<mms::HostResponse, mms::HostError> {
        use mms::{HostResponse as S, TransportValue as V};
        let settings = self.input_settings.as_deref_mut().ok_or_else(|| {
            mms::HostError::unavailable("InputSettings.xr", "input settings are unavailable")
        })?;
        match args {
            [] => Ok(S::Transport(V::String(settings.seat_button().as_str().into()))),
            [V::String(name)] => {
                let button = SeatButton::parse(name).ok_or_else(|| {
                    mms::HostError::failure(
                        "InputSettings.xr.set_seat_button",
                        "expected \"a\" or \"b\"",
                    )
                })?;
                settings.set_seat_button(button, self.emit);
                Ok(S::Unit)
            }
            _ => Err(mms::HostError::failure(
                "InputSettings.xr",
                "expected a button name",
            )),
        }
    }

    /// The expression stick (`voice` false) or the voice button: read with no
    /// arguments, set with a name.
    pub(super) fn invoke_input_choice(
        &mut self,
        voice: bool,
        args: &[mms::TransportValue],
    ) -> Result<mms::HostResponse, mms::HostError> {
        use mms::{HostResponse as S, TransportValue as V};
        let settings = self.input_settings.as_deref_mut().ok_or_else(|| {
            mms::HostError::unavailable("InputSettings", "input settings are unavailable")
        })?;
        match args {
            [] if voice => Ok(S::Transport(V::String(settings.voice_button().as_str().into()))),
            [] => Ok(S::Transport(V::String(settings.expression_stick().as_str().into()))),
            [V::String(name)] if voice => {
                let button = VoiceButton::parse(name).ok_or_else(|| {
                    mms::HostError::failure(
                        "InputSettings.voice.set_button",
                        "expected \"mute\" or \"push_to_talk\"",
                    )
                })?;
                settings.set_voice_button(button, self.emit);
                Ok(S::Unit)
            }
            [V::String(name)] => {
                let stick = ExpressionStick::parse(name).ok_or_else(|| {
                    mms::HostError::failure(
                        "InputSettings.xr.set_expression_stick",
                        "expected \"stick\", \"grip\" or \"off\"",
                    )
                })?;
                settings.set_expression_stick(stick, self.emit);
                Ok(S::Unit)
            }
            _ => Err(mms::HostError::failure("InputSettings", "expected a setting name")),
        }
    }
}
