//! A bounded offline replay for the classroom, with the verdict computed in Rust.
use crate::{FfiCoord, FfiDirection, KarelFfiError};
use karel_core::{ActionKind, Limits, Session, StepEvent};
use karel_lessons::{FaroProgramId, faro::FaroRoute};

#[derive(uniffi::Record)]
pub struct FaroFrame {
    pub position: FfiCoord,
    pub heading: FfiDirection,
    pub bag: u32,
    pub cells: Vec<u32>,
    pub action: String,
}

#[derive(uniffi::Record)]
pub struct FaroReplay {
    pub width: u32,
    pub height: u32,
    pub path: Vec<FfiCoord>,
    pub frames: Vec<FaroFrame>,
    pub defect: Option<FfiCoord>,
    pub minimal: bool,
    pub inconclusive: bool,
}

#[uniffi::export]
pub fn faro_replay(rule: String, cells: Option<Vec<u32>>) -> Result<FaroReplay, KarelFfiError> {
    route_replay(rule, cells, false)
}

#[uniffi::export]
pub fn route_replay(
    rule: String,
    cells: Option<Vec<u32>>,
    large: bool,
) -> Result<FaroReplay, KarelFfiError> {
    let rule = FaroProgramId::from_id(&rule).ok_or(KarelFfiError::InvalidChallenge)?;
    let route = FaroRoute::new(rule, cells, large).map_err(|_| KarelFfiError::InvalidChallenge)?;
    let mut session = Session::new(
        route.program.clone(),
        route.initial_world.clone(),
        // The UI rewinds through the returned frames, so a second history of
        // complete VM states would be discarded without ever being read.
        Limits {
            max_history_entries: 0,
            ..Limits::classroom_v1()
        },
    );
    let mut frames = Vec::new();
    let mut action = "Inicio";
    loop {
        let world = session.state().world();
        let cells = route
            .path
            .iter()
            .map(|&c| {
                world
                    .beepers_at(c)
                    .map(|v| v.as_finite().unwrap_or_default())
            })
            .collect::<Result<Vec<_>, _>>()?;
        frames.push(FaroFrame {
            position: world.karel_pos().into(),
            heading: world.karel_dir().into(),
            bag: world.karel_bag().as_finite().unwrap_or_default(),
            cells,
            action: action.to_owned(),
        });
        if session.state().is_finished() {
            break;
        }
        action = match session.step_forward()? {
            StepEvent::Action { kind, .. } => match kind {
                ActionKind::Moved => "Avanza",
                ActionKind::TurnedLeft => "Gira a la izquierda",
                ActionKind::PickedBeeper => "Recoge una ficha",
                ActionKind::PutBeeper => "Deja una ficha",
                ActionKind::TurnedOff => "Se apaga",
            },
            StepEvent::Branch { result: true, .. } => "Detecta una ficha",
            StepEvent::Branch { result: false, .. } => "Casilla vacía",
            StepEvent::RepeatStep { .. } => "Repite",
            StepEvent::Halted { .. } => "Fin del recorrido",
        };
    }
    let verdict = route.verdict(&session)?;
    Ok(FaroReplay {
        width: route.initial_world.width(),
        height: route.initial_world.height(),
        path: route.path.into_iter().map(Into::into).collect(),
        frames,
        defect: verdict.defect.map(Into::into),
        minimal: verdict.minimal,
        inconclusive: verdict.inconclusive,
    })
}
