//! Versioned source/structured-program API. No compiler or JS runtime on the client.
use crate::{FfiWorldConfig, convert::build_world};
use karel_core::language::{Budget, CheckedModule, Debugger, Dialect, Module, parse, xml};
use std::sync::{Arc, Mutex, MutexGuard};
#[derive(Debug, Clone, Copy, uniffi::Enum)]
pub enum SourceFormat {
    Pascal,
    Java,
    ModuleJson,
}
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum SourceError {
    #[error("{detail}")]
    Invalid { detail: String },
    #[error("unavailable debugger")]
    Poisoned,
}
fn invalid(e: impl std::fmt::Display) -> SourceError {
    SourceError::Invalid {
        detail: e.to_string(),
    }
}
fn decode(source: &str, format: SourceFormat) -> Result<Module, SourceError> {
    match format {
        SourceFormat::ModuleJson => serde_json::from_str(source).map_err(invalid),
        SourceFormat::Pascal => parse(source, Dialect::Pascal).map_err(invalid),
        SourceFormat::Java => parse(source, Dialect::Java).map_err(invalid),
    }
}
#[derive(uniffi::Object)]
pub struct KarelCode {
    checked: CheckedModule,
}
#[uniffi::export]
impl KarelCode {
    #[uniffi::constructor]
    pub fn new(source: String, format: SourceFormat) -> Result<Arc<Self>, SourceError> {
        let module = decode(&source, format)?;
        let checked = CheckedModule::new(module).map_err(invalid)?;
        Ok(Arc::new(Self { checked }))
    }
    pub fn render(&self, format: SourceFormat) -> Result<String, SourceError> {
        match format {
            SourceFormat::ModuleJson => {
                serde_json::to_string(self.checked.module()).map_err(invalid)
            }
            SourceFormat::Pascal => Ok(self.checked.render(Dialect::Pascal)),
            SourceFormat::Java => Ok(self.checked.render(Dialect::Java)),
        }
    }
    pub fn run_xml(&self, input: String) -> Result<String, SourceError> {
        let case = xml::input(&input).map_err(invalid)?;
        let report = self.checked.code().run(case.world.clone(), case.budget);
        case.output(&report).map_err(invalid)
    }
    pub fn run_world(
        &self,
        world: FfiWorldConfig,
        budget_json: Option<String>,
    ) -> Result<String, SourceError> {
        let budget = budget_json
            .map(|v| serde_json::from_str::<Budget>(&v))
            .transpose()
            .map_err(invalid)?
            .unwrap_or_default();
        let report = self
            .checked
            .code()
            .run(build_world(world).map_err(invalid)?, budget);
        serde_json::to_string(&report).map_err(invalid)
    }
    pub fn debug_xml(
        &self,
        input: String,
        history: u32,
    ) -> Result<Arc<KarelDebugger>, SourceError> {
        let case = xml::input(&input).map_err(invalid)?;
        Ok(Arc::new(KarelDebugger(Mutex::new(
            self.checked
                .code()
                .session(case.world, case.budget, history as usize),
        ))))
    }
    pub fn debug_world(
        &self,
        world: FfiWorldConfig,
        budget_json: Option<String>,
        history: u32,
    ) -> Result<Arc<KarelDebugger>, SourceError> {
        let budget = budget_json
            .map(|v| serde_json::from_str::<Budget>(&v))
            .transpose()
            .map_err(invalid)?
            .unwrap_or_default();
        Ok(Arc::new(KarelDebugger(Mutex::new(
            self.checked.code().session(
                build_world(world).map_err(invalid)?,
                budget,
                history as usize,
            ),
        ))))
    }
}
#[derive(uniffi::Object)]
pub struct KarelDebugger(Mutex<Debugger>);
impl KarelDebugger {
    fn lock(&self) -> Result<MutexGuard<'_, Debugger>, SourceError> {
        self.0.lock().map_err(|_| SourceError::Poisoned)
    }
}
#[uniffi::export]
impl KarelDebugger {
    pub fn step_forward(&self) -> Result<bool, SourceError> {
        Ok(self.lock()?.step_forward())
    }
    pub fn step_backward(&self) -> Result<bool, SourceError> {
        Ok(self.lock()?.step_backward())
    }
    pub fn step_over(&self) -> Result<(), SourceError> {
        self.lock()?.step_over();
        Ok(())
    }
    pub fn step_out(&self) -> Result<(), SourceError> {
        self.lock()?.step_out();
        Ok(())
    }
    pub fn resume(&self) -> Result<(), SourceError> {
        self.lock()?.resume();
        Ok(())
    }
    pub fn reset(&self) -> Result<(), SourceError> {
        self.lock()?.reset();
        Ok(())
    }
    pub fn set_breakpoints(&self, lines: Vec<u32>) -> Result<(), SourceError> {
        *self.lock()?.breakpoints() = lines.into_iter().collect();
        Ok(())
    }
    pub fn next_line(&self) -> Result<Option<u32>, SourceError> {
        Ok(self.lock()?.line())
    }
    pub fn report_json(&self) -> Result<String, SourceError> {
        serde_json::to_string(self.lock()?.report()).map_err(invalid)
    }
    pub fn stack_json(&self, max_frames: u32) -> Result<String, SourceError> {
        let d = self.lock()?;
        let frames: Vec<_> = d.stack().rev().take(max_frames as usize).collect();
        serde_json::to_string(&frames).map_err(invalid)
    }
}
