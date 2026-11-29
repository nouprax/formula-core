//! MathJax's `physics/PhysicsConfiguration.ts`.

use crate::tex::options::{Def, Defaults};

use crate::tex::configuration::Configuration;
use crate::tex::map_handler::MapHandler;
use crate::tex::types::HandlerType;

use super::mappings;

const OPTIONS: Defaults = &[(
    "physics",
    Def::Map(&[
        ("italicdiff", Def::Bool(false)),
        ("arrowdel", Def::Bool(false)),
    ]),
)];

fn maps(registry: &mut MapHandler) {
    mappings::register(registry);
    registry.register(std::rc::Rc::new(crate::tex::token_map::CommandMap::new(
        "Physics-tex",
        Some(&*super::methods::PHYSICS_TEX),
    )));
}

/// `PhysicsConfiguration`; `Physics-tex`, listed last and so looked in
/// first, has physics.sty's definitions of the commands of its sections
/// 2.1 to 2.7 (MathJax's are its own; `\flatfrac` stays MathJax's, as
/// MathJax has no `\slash`).
pub(crate) static CONFIGURATION: Configuration = Configuration {
    name: "physics",
    handler: &[
        (
            HandlerType::Macro,
            &[
                "Physics-automatic-bracing-macros",
                "Physics-vector-macros",
                "Physics-vector-mo",
                "Physics-vector-mi",
                "Physics-derivative-macros",
                "Physics-expressions-macros",
                "Physics-quick-quad-macros",
                "Physics-bra-ket-macros",
                "Physics-matrix-macros",
                "Physics-tex",
            ],
        ),
        (HandlerType::Character, &["Physics-characters"]),
        (HandlerType::Environment, &["Physics-aux-envs"]),
    ],
    options: OPTIONS,
    maps,
    requires: &["ams", "boldsymbol"],
    ..Configuration::EMPTY
};
