//! The Microsoft Store package (MSIX): whether Plainly runs from one, and its startup task.
//! A packaged app's Run key is ignored, so Start with Windows goes through the startup task
//! declared in the manifest (`src-tauri/windows/msix/AppxManifest.xml`).

use windows::ApplicationModel::Activation::ActivationKind;
use windows::ApplicationModel::{
    AppInstance, Package, PackageSignatureKind, StartupTask, StartupTaskState,
};
use windows::Services::Store::StoreContext;
use windows::Win32::Foundation::APPMODEL_ERROR_NO_PACKAGE;
use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
use windows::core::HSTRING;

use super::os_err;
use crate::{Error, License, STARTUP_TASK_ID};

/// Whether this process runs from an MSIX package (the Microsoft Store build).
pub fn is_packaged() -> bool {
    let mut len = 0u32;
    // SAFETY: asks only for the name's length (no buffer); a packaged process answers
    // ERROR_INSUFFICIENT_BUFFER, an unpackaged one APPMODEL_ERROR_NO_PACKAGE.
    let rc = unsafe { GetCurrentPackageFullName(&mut len, None) };
    rc != APPMODEL_ERROR_NO_PACKAGE
}

/// Whether Windows started this packaged process through its startup task (at sign-in).
pub fn started_by_startup_task() -> bool {
    AppInstance::GetActivatedEventArgs()
        .and_then(|args| args.Kind())
        .is_ok_and(|kind| kind == ActivationKind::StartupTask)
}

fn startup_task() -> Result<StartupTask, Error> {
    StartupTask::GetAsync(&HSTRING::from(STARTUP_TASK_ID))
        .and_then(|op| op.join())
        .map_err(os_err)
}

fn is_on(state: StartupTaskState) -> bool {
    matches!(
        state,
        StartupTaskState::Enabled | StartupTaskState::EnabledByPolicy
    )
}

/// Whether the package's startup task is on (it starts off: only the person turns it on).
pub fn startup_task_enabled() -> Result<bool, Error> {
    Ok(is_on(startup_task()?.State().map_err(os_err)?))
}

/// Turns the package's startup task on or off and returns whether it is on now. Turning it
/// on can fail to take: the person (Task Manager, Settings > Apps > Startup) or a policy
/// turned it off, and only they can turn it back on.
pub fn set_startup_task(enabled: bool) -> Result<bool, Error> {
    let task = startup_task()?;
    let state = task.State().map_err(os_err)?;
    let state = match (enabled, state) {
        (true, StartupTaskState::Disabled) => task
            .RequestEnableAsync()
            .and_then(|op| op.join())
            .map_err(os_err)?,
        (false, StartupTaskState::Enabled) => {
            task.Disable().map_err(os_err)?;
            task.State().map_err(os_err)?
        }
        _ => state,
    };
    Ok(is_on(state))
}

/// The app's Store licence. Windows answers from its own cached licence (it works offline);
/// the app sends nothing itself. Only a Store trial is ever limited: a package that isn't
/// from the Store, or one that was bought, is `Full`.
pub fn store_license() -> Result<License, Error> {
    // A package Windows didn't get from the Store (a test copy, one installed by hand) has
    // no Store licence, and Windows reports it as an ended trial: found by the Store smoke
    // test on 3 December 2026. Only a Store-signed package has a licence to check.
    let signature = Package::Current()
        .and_then(|p| p.SignatureKind())
        .map_err(os_err)?;
    if signature != PackageSignatureKind::Store {
        return Ok(License::Full);
    }
    let license = StoreContext::GetDefault()
        .and_then(|store| store.GetAppLicenseAsync())
        .and_then(|op| op.join())
        .map_err(os_err)?;
    if !license.IsTrial().map_err(os_err)? {
        return Ok(License::Full);
    }
    if !license.IsActive().map_err(os_err)? {
        return Ok(License::TrialEnded);
    }
    // TimeSpan counts 100-nanosecond ticks.
    let remaining = license.TrialTimeRemaining().map_err(os_err)?.Duration / 10_000_000;
    Ok(License::trial(remaining))
}
