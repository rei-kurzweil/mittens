//! `App` namespace: ask the embedding application to switch scenes; `Env`: launch options.
use super::runtime_config::{MittensApi, MittensBinding};
use crate::engine::app_launch::{self, LaunchRequest};
use meow_meow_script as mms;

pub(super) fn register(builder: &mut mms::RuntimeSpecBuilder<MittensBinding>) {
    builder.namespace("App", |namespace| {
        namespace.api(
            "launch",
            mms::ValueSignature::new(vec![mms::ValueType::String], mms::ValueType::Null),
            MittensBinding::Api(MittensApi::AppLaunch),
        );
        namespace.api(
            "home",
            mms::ValueSignature::new(Vec::new(), mms::ValueType::Null),
            MittensBinding::Api(MittensApi::AppHome),
        );
        namespace.api(
            "last_error",
            mms::ValueSignature::new(Vec::new(), mms::ValueType::String),
            MittensBinding::Api(MittensApi::AppLastError),
        );
        namespace.api(
            "launcher_pins",
            mms::ValueSignature::new([], mms::ValueType::String),
            MittensBinding::Api(MittensApi::AppLauncherPins),
        );
        namespace.api(
            "save_launcher_pins",
            mms::ValueSignature::new([mms::ValueType::String], mms::ValueType::Null),
            MittensBinding::Api(MittensApi::AppSaveLauncherPins),
        );
        namespace.api(
            "launcher_theme",
            mms::ValueSignature::new([], mms::ValueType::String),
            MittensBinding::Api(MittensApi::AppLauncherTheme),
        );
        namespace.api(
            "save_launcher_theme",
            mms::ValueSignature::new([mms::ValueType::String], mms::ValueType::Null),
            MittensBinding::Api(MittensApi::AppSaveLauncherTheme),
        );
    });
    // Launch options: Env.get("MITTENS_VIEW") is that environment variable,
    // or "" when unset. Only MITTENS_* variables are readable, so a scene
    // can't read the rest of the environment (tokens, paths).
    builder.namespace("Env", |namespace| {
        namespace.api(
            "get",
            mms::ValueSignature::new(vec![mms::ValueType::String], mms::ValueType::String),
            MittensBinding::Api(MittensApi::EnvGet),
        );
    });
}

pub(super) fn supports(api: MittensApi) -> bool {
    matches!(
        api,
        MittensApi::AppLaunch
            | MittensApi::AppHome
            | MittensApi::AppLastError
            | MittensApi::EnvGet
            | MittensApi::AppLauncherPins
            | MittensApi::AppSaveLauncherPins
            | MittensApi::AppLauncherTheme
            | MittensApi::AppSaveLauncherTheme
    )
}

pub(super) fn invoke(
    api: MittensApi,
    args: Vec<mms::TransportValue>,
) -> Result<mms::HostResponse, mms::HostError> {
    use mms::TransportValue as V;
    let (operation, request) = match (api, args.as_slice()) {
        (MittensApi::AppLaunch, [V::String(path)]) => {
            ("App.launch", LaunchRequest::Scene(path.clone()))
        }
        (MittensApi::AppLaunch, _) => {
            return Err(mms::HostError::failure(
                "App.launch",
                "expected one string path argument",
            ));
        }
        (MittensApi::AppHome, []) => ("App.home", LaunchRequest::Home),
        (MittensApi::EnvGet, [V::String(name)]) => {
            return Ok(mms::HostResponse::Transport(V::String(launch_option(name))));
        }
        (MittensApi::EnvGet, _) => {
            return Err(mms::HostError::failure(
                "Env.get",
                "expected one string name",
            ));
        }
        (MittensApi::AppLastError, []) => {
            return Ok(mms::HostResponse::Transport(V::String(
                app_launch::last_error(),
            )));
        }
        (MittensApi::AppLauncherPins, []) => {
            return Ok(mms::HostResponse::Transport(V::String(
                app_launch::pins_json(),
            )));
        }
        (MittensApi::AppSaveLauncherPins, [V::String(source)]) => {
            app_launch::save_pins_json(source)
                .map_err(|e| mms::HostError::failure("App.save_launcher_pins", e))?;
            return Ok(mms::HostResponse::Unit);
        }
        (MittensApi::AppLauncherTheme, []) => {
            return Ok(mms::HostResponse::Transport(V::String(
                app_launch::launcher_theme(),
            )));
        }
        (MittensApi::AppSaveLauncherTheme, [V::String(theme)]) => {
            app_launch::save_launcher_theme(theme)
                .map_err(|error| mms::HostError::failure("App.save_launcher_theme", error))?;
            return Ok(mms::HostResponse::Unit);
        }
        (api, _) => {
            return Err(mms::HostError::failure(
                format!("{api:?}"),
                "expects no arguments",
            ));
        }
    };
    app_launch::request(request).map_err(|error| mms::HostError::unavailable(operation, error))?;
    Ok(mms::HostResponse::Unit)
}

/// A MITTENS_* environment variable's value, or "" when unset or not MITTENS_*.
fn launch_option(name: &str) -> String {
    if !name.starts_with("MITTENS_") {
        return String::new();
    }
    std::env::var(name).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_mittens_variables_are_readable() {
        assert_eq!(launch_option("HOME"), "");
        assert_eq!(launch_option("MITTENS_SURELY_UNSET_FOR_THIS_TEST"), "");
    }
}
