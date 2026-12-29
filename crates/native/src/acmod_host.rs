//! PLAN-1172 (AC-HOST B layer): the host service table.
//!
//! A state-root module that touches a host-stateful service (HTTP, the
//! editor, files) calls it through a table the host injects per instance
//! (`acmod.host.bind.v1`), never through a DLL import (the import audit
//! stays kernel32/bcrypt). Every service call goes through the host's
//! journal with a per-attempt sequence number, so a handler that meets an
//! unfinished call can end its attempt with [`SUSPENDED`] and be replayed
//! from its entry once the result is in.
//!
//! The contract in one place: the catalog ([`SERVICES`]), the frame
//! ([`HostFrame`]), the table ([`HostTable`]) and the status words.

use std::collections::BTreeSet;

use ace_av_core::mir::{CalleeRef, MirInstr, MirModule};

/// The table ABI tag a host writes into [`HostTable::abi`].
pub const TABLE_ABI: u32 = 1;
/// Same frame layout with the AGE identity services appended to the catalog.
pub const ASSET_TABLE_ABI: u32 = 2;
/// Adds the typed 2D graphics frame, keeping both earlier catalog prefixes.
pub const GRAPHICS_TABLE_ABI: u32 = 3;
/// Adds the typed Model3D GLB content identity to the existing catalog.
pub const MODEL_TABLE_ABI: u32 = 4;
/// Adds the typed Image2D PNG content identity to the existing catalog.
pub const IMAGE_TABLE_ABI: u32 = 5;
/// PLAN-1193: adds `age.instance.dispatch.v1` on top of the frozen v1..v5 tiers.
pub const INSTANCE_DISPATCH_TABLE_ABI: u32 = 6;
/// PLAN-1190: adds widget process-exit and env-get host services (v7 tier).
pub const WIDGET_PROCESS_TABLE_ABI: u32 = 7;
/// Desktop editor operations, including the extended anchor request.
pub const EDITOR_TABLE_ABI: u32 = 8;
/// The v7 host table remains frozen even as newer services append to it.
pub const EDITOR_SERVICE_START: u32 = 49;
pub const EDITOR_SERVICE_COUNT: u32 = 64;
pub const EDITOR_TABLE_ABI_NAME: &str = "ac.host.table/8";
/// Only explicit open/save dialogs extend the catalog beyond ABI 8.
pub const DIALOG_TABLE_ABI: u32 = 9;
pub const DIALOG_SERVICE_COUNT: u32 = 66;
pub const DIALOG_TABLE_ABI_NAME: &str = "ac.host.table/9";
/// Desktop document and plugin operations append to the frozen dialog table.
pub const DESKTOP_TABLE_ABI: u32 = 10;
pub const DESKTOP_SERVICE_COUNT: u32 = 104;
pub const DESKTOP_TABLE_ABI_NAME: &str = "ac.host.table/10";
/// The frozen v1 prefix. Extending the catalog cannot change this count.
pub const LEGACY_SERVICE_COUNT: u32 = 27;
pub const ASSET_SERVICE_COUNT: u32 = 29;
pub const GRAPHICS_SERVICE_COUNT: u32 = 44;
pub const MODEL_SERVICE_COUNT: u32 = 45;
pub const IMAGE_SERVICE_COUNT: u32 = 46;
/// The v6 tier's count (instance dispatch is the single v6 addition).
pub const INSTANCE_DISPATCH_SERVICE_COUNT: u32 = 47;
/// The v7 tier's first id (both widget process/env services).
pub const WIDGET_PROCESS_SERVICE_COUNT: u32 = 47;
pub const LEGACY_TABLE_ABI_NAME: &str = "ac.host.table/1";
pub const ASSET_TABLE_ABI_NAME: &str = "ac.host.table/2";
pub const GRAPHICS_TABLE_ABI_NAME: &str = "ac.host.table/3";
pub const MODEL_TABLE_ABI_NAME: &str = "ac.host.table/4";
pub const IMAGE_TABLE_ABI_NAME: &str = "ac.host.table/5";
pub const INSTANCE_DISPATCH_TABLE_ABI_NAME: &str = "ac.host.table/6";
pub const WIDGET_PROCESS_TABLE_ABI_NAME: &str = "ac.host.table/7";
/// One binding per instance. An AGE resource initializer needs it before init.
pub const BIND_SYMBOL: &str = "acmod.host.bind.v1";
/// The entry's answer when the attempt suspended (rolled back, replayable).
pub const SUSPENDED: i32 = 1;
/// The table call's answer when the request was registered and is pending.
pub const HOST_PENDING: i32 = 1;

pub const ST_UNBOUND: i32 = -1101;
pub const ST_UNSUPPORTED: i32 = -1102;
pub const ST_DENIED: i32 = -1103;
pub const ST_REENTRY: i32 = -1104;
pub const ST_DEADLINE: i32 = -1105;
pub const ST_CANCELLED: i32 = -1106;
pub const ST_HOST_FAILURE: i32 = -1107;
pub const ST_FRAME: i32 = -1108;
pub const ST_BUDGET: i32 = -1109;
pub const ST_JOURNAL_MISMATCH: i32 = -1110;
pub const ST_ATTEMPT_LIMIT: i32 = -1111;
pub const ST_ALREADY_BOUND: i32 = -1112;

/// The name of a host status word (hosts spell it in their error text).
pub fn status_name(status: i32) -> Option<&'static str> {
    Some(match status {
        ST_UNBOUND => "ac.host.unbound",
        ST_UNSUPPORTED => "ac.host.unsupported-service",
        ST_DENIED => "ac.host.denied",
        ST_REENTRY => "ac.host.reentry",
        ST_DEADLINE => "ac.host.deadline",
        ST_CANCELLED => "ac.host.cancelled",
        ST_HOST_FAILURE => "ac.host.failure",
        ST_FRAME => "ac.host.frame",
        ST_BUDGET => "ac.host.budget",
        ST_JOURNAL_MISMATCH => "ac.host.journal-mismatch",
        ST_ATTEMPT_LIMIT => "ac.host.attempt-limit",
        ST_ALREADY_BOUND => "ac.host.already-bound",
        _ => return None,
    })
}

/// How a service's arguments and result cross the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// `(Str) -> Str`
    TextText,
    /// `(Str, Str) -> Str`
    Text2Text,
    /// `(Str) -> Dyn` (the module parses the host's text)
    TextJson,
    /// Checked editor requests with borrowed text and/or scalar arguments.
    EditorText,
    EditorBool,
    EditorInt,
    EditorI64,
    /// Five or six arguments using the existing EditorFrame extension.
    EditorWideText,
    /// The schedule request carries seven more arguments after HostFrame.
    EditorAnchor,
    /// `(Str) -> I32`
    TextInt,
    /// `(Str) -> Bool`
    TextBool,
    /// `(Str, Str) -> Bool`
    Text2Bool,
    /// `(Str, Str) -> Unit` (status only)
    Text2Unit,
    /// `(I32) -> Unit` (status only)
    IntUnit,
    /// `(Str, I32) -> Str`
    TextIntText,
    /// `(Str, I32) -> Bool`
    TextIntBool,
    /// A confined AGE loader returning the nominal (SHA-256, byte length) port.
    AssetIdentity {
        port: &'static str,
    },
    /// A confined AGE PNG loader returning the nominal `Image2D`
    /// `(sha256, byte_length, width, height)` port through [`Image2DFrame`].
    Image2DIdentity,
    Graphics,
}

/// Asset result: `a` borrows exactly 64 hex bytes through the call, and `b`
/// is the nonnegative file/closure byte count. The guest copies the digest.
pub const ASSET_IDENTITY_RESULT: u32 = 5;
/// Image2D result: `out.a` borrows 64 hex bytes, `out.b` is the PNG byte count,
/// and `Image2DFrame::{width, height}` carry the positive PNG IHDR extents.
pub const IMAGE2D_IDENTITY_RESULT: u32 = 7;
pub const ASSET_DIGEST_BYTES: u32 = 64;

/// One host service: symbol, signature and capability declared together.
#[derive(Debug)]
pub struct ServiceSpec {
    pub symbol: &'static str,
    /// The signature id the receipt carries and the host matches.
    pub sig: &'static str,
    pub capability: &'static str,
    /// The call may come back pending (the attempt suspends).
    pub suspend: bool,
    /// The call changes something outside the state root (a request, a
    /// file, the editor). A rollback does not undo it, so a dispatch that
    /// has to give way must not issue it.
    pub effect: bool,
    pub shape: Shape,
}

impl ServiceSpec {
    const fn new(
        symbol: &'static str,
        sig: &'static str,
        capability: &'static str,
        suspend: bool,
        effect: bool,
        shape: Shape,
    ) -> Self {
        ServiceSpec {
            symbol,
            sig,
            capability,
            suspend,
            effect,
            shape,
        }
    }
}

const fn s(
    symbol: &'static str,
    sig: &'static str,
    capability: &'static str,
    suspend: bool,
    effect: bool,
    shape: Shape,
) -> ServiceSpec {
    ServiceSpec::new(symbol, sig, capability, suspend, effect, shape)
}

/// The catalog. A service's id is its index here, so ids are stable across
/// module builds and both sides derive them from the same list.
pub const SERVICES: &[ServiceSpec] = &[
    s(
        "auto.http.get.v1",
        "(str)->str",
        "http.client/1",
        true,
        true,
        Shape::TextText,
    ),
    s(
        "auto.http.get-json.v1",
        "(str)->json",
        "http.client/1",
        true,
        true,
        Shape::TextJson,
    ),
    s(
        "auto.http.post.v1",
        "(str,str)->str",
        "http.client/1",
        true,
        true,
        Shape::Text2Text,
    ),
    s(
        "auto.http.post-json.v1",
        "(str,str)->str",
        "http.client/1",
        true,
        true,
        Shape::Text2Text,
    ),
    s(
        "auto.http.put.v1",
        "(str,str)->str",
        "http.client/1",
        true,
        true,
        Shape::Text2Text,
    ),
    s(
        "auto.http.put-json.v1",
        "(str,str)->str",
        "http.client/1",
        true,
        true,
        Shape::Text2Text,
    ),
    s(
        "auto.http.patch.v1",
        "(str,str)->str",
        "http.client/1",
        true,
        true,
        Shape::Text2Text,
    ),
    s(
        "auto.http.patch-json.v1",
        "(str,str)->str",
        "http.client/1",
        true,
        true,
        Shape::Text2Text,
    ),
    s(
        "auto.http.delete.v1",
        "(str)->str",
        "http.client/1",
        true,
        true,
        Shape::TextText,
    ),
    s(
        "auto.widget.editor.cursor-line.v1",
        "(str)->i32",
        "widget.editor/1",
        false,
        false,
        Shape::TextInt,
    ),
    s(
        "auto.widget.editor.cursor-col.v1",
        "(str)->i32",
        "widget.editor/1",
        false,
        false,
        Shape::TextInt,
    ),
    s(
        "auto.widget.editor.text.v1",
        "(str)->str",
        "widget.editor/1",
        false,
        false,
        Shape::TextText,
    ),
    s(
        "auto.widget.editor.set-text.v1",
        "(str,str)->bool",
        "widget.editor/1",
        false,
        true,
        Shape::Text2Bool,
    ),
    s(
        "auto.widget.editor.selection-len.v1",
        "(str)->i32",
        "widget.editor/1",
        false,
        false,
        Shape::TextInt,
    ),
    s(
        "auto.widget.editor.undo.v1",
        "(str)->bool",
        "widget.editor/1",
        false,
        true,
        Shape::TextBool,
    ),
    s(
        "auto.widget.editor.redo.v1",
        "(str)->bool",
        "widget.editor/1",
        false,
        true,
        Shape::TextBool,
    ),
    s(
        "auto.widget.editor.select-all.v1",
        "(str)->bool",
        "widget.editor/1",
        false,
        true,
        Shape::TextBool,
    ),
    s(
        "auto.widget.editor.cut.v1",
        "(str)->bool",
        "widget.editor/1",
        false,
        true,
        Shape::TextBool,
    ),
    s(
        "auto.widget.editor.copy.v1",
        "(str)->bool",
        "widget.editor/1",
        false,
        true,
        Shape::TextBool,
    ),
    s(
        "auto.widget.editor.paste.v1",
        "(str)->bool",
        "widget.editor/1",
        false,
        true,
        Shape::TextBool,
    ),
    s(
        "auto.widget.editor.fold-toggle.v1",
        "(str,i32)->bool",
        "widget.editor/1",
        false,
        true,
        Shape::TextIntBool,
    ),
    s(
        "auto.widget.editor.fold-hidden-count.v1",
        "(str)->i32",
        "widget.editor/1",
        false,
        false,
        Shape::TextInt,
    ),
    s(
        "auto.widget.file.exists.v1",
        "(str)->bool",
        "widget.host/1",
        false,
        false,
        Shape::TextBool,
    ),
    s(
        "auto.widget.file.read-text.v1",
        "(str)->str",
        "widget.host/1",
        false,
        false,
        Shape::TextText,
    ),
    s(
        "auto.widget.file.write-text.v1",
        "(str,str)->unit",
        "widget.host/1",
        false,
        true,
        Shape::Text2Unit,
    ),
    s(
        "auto.widget.fs.join.v1",
        "(str,str)->str",
        "widget.host/1",
        false,
        false,
        Shape::Text2Text,
    ),
    s(
        "auto.widget.fs.tree.v1",
        "(str,i32)->str",
        "widget.host/1",
        false,
        false,
        Shape::TextIntText,
    ),
    s(
        ace_core::source::age_resources::TILE_MAP_LOAD_SYMBOL,
        "(str)->TileMapAsset",
        ace_core::source::age_resources::CAP_AGE2D_TILEMAP,
        false,
        false,
        Shape::AssetIdentity {
            port: ace_core::source::age_resources::TILE_MAP_PORT,
        },
    ),
    s(
        ace_core::source::age_resources::SCENE_ASSET_LOAD_SYMBOL,
        "(str)->SceneAsset",
        ace_core::source::age_resources::CAP_AGE3D_SCENE_ASSET,
        false,
        false,
        Shape::AssetIdentity {
            port: ace_core::source::age_resources::SCENE_ASSET_PORT,
        },
    ),
    graphics(
        "age.query2d.segment.v1",
        "(i32,bool,f32,f32,f32,f32)->Cast2D",
        "age2d.query",
    ),
    graphics(
        "age.query2d.sweep.v1",
        "(i32,bool,f32,f32)->Sweep2D",
        "age2d.query",
    ),
    graphics("age.input.space.v1", "()->i32", "age2d.input"),
    graphics("age.input.x.v1", "()->f32", "age2d.input"),
    graphics("age.input.y.v1", "()->f32", "age2d.input"),
    graphics("age.input.pressed.v1", "(i32)->bool", "age2d.input"),
    graphics("age.tick.dt.v1", "()->f32", "age2d.input"),
    graphics("age.row.place.v1", "(i32,f32,f32)->i32", "age2d.scene"),
    graphics("age.row.shift.v1", "(i32,f32,f32)->i32", "age2d.scene"),
    graphics("age.row.show.v1", "(i32,bool)->i32", "age2d.scene"),
    graphics("age.row.world.v1", "(i32,i32)->f32", "age2d.scene"),
    graphics("age.row.local.v1", "(i32,i32)->f32", "age2d.scene"),
    graphics(
        "age.render2d.spawn.v1",
        "(str,f32,f32)->i32",
        "age2d.sprite",
    ),
    graphics("age.render2d.despawn.v1", "(i32)->i32", "age2d.sprite"),
    graphics(
        "age.render2d.frame.v1",
        "(i32,str,i32,i32)->i32",
        "age2d.sprite",
    ),
    s(
        ace_core::source::age_resources::MODEL3D_GLB_SYMBOL,
        "(str)->Model3D",
        ace_core::source::age_resources::CAP_AGE3D_RESOURCE,
        false,
        false,
        Shape::AssetIdentity { port: "Model3D" },
    ),
    s(
        "age.image2d.png.v1",
        "(str)->Image2D",
        ace_core::source::age_resources::CAP_AGE2D_SPRITE,
        false,
        false,
        Shape::Image2DIdentity,
    ),
    graphics(
        ace_core::source::age_resources::INSTANCE_DISPATCH_SYMBOL,
        "(i32,str)->i32",
        ace_core::source::age_resources::CAP_AGE2D_SCENE,
    ),
    s(
        "auto.widget.process.exit.v1",
        "(i32)->unit",
        "widget.host/1",
        false,
        true,
        Shape::IntUnit,
    ),
    s(
        "auto.widget.env.get.v1",
        "(str)->str",
        "widget.host/1",
        false,
        false,
        Shape::TextText,
    ),
    // ABI 8 keeps every existing service id and the common HostFrame prefix.
    s(
        "auto.widget.editor.view-snapshot.v1",
        "(str)->str",
        "widget.editor/1",
        false,
        false,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.view-restore.v1",
        "(str,str,i32)->str",
        "widget.editor/1",
        false,
        true,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.focus.v1",
        "(str)->bool",
        "widget.editor/1",
        false,
        true,
        Shape::EditorBool,
    ),
    s(
        "auto.widget.editor.read-mode-copy.v1",
        "()->bool",
        "widget.editor/1",
        false,
        true,
        Shape::EditorBool,
    ),
    s(
        "auto.widget.editor.read-mode-select-all.v1",
        "()->bool",
        "widget.editor/1",
        false,
        true,
        Shape::EditorBool,
    ),
    s(
        "auto.widget.editor.get-selection.v1",
        "(str)->str",
        "widget.editor/1",
        false,
        false,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.set-find-highlights.v1",
        "(str,str,i32)->bool",
        "widget.editor/1",
        false,
        true,
        Shape::EditorBool,
    ),
    s(
        "auto.widget.editor.replace-range.v1",
        "(str,i32,i32,str)->bool",
        "widget.editor/1",
        false,
        true,
        Shape::EditorBool,
    ),
    s(
        "auto.widget.editor.replace-batch.v1",
        "(str,str)->bool",
        "widget.editor/1",
        false,
        true,
        Shape::EditorBool,
    ),
    s(
        "auto.widget.editor.extract-outline.v1",
        "(str,str,i32)->str",
        "widget.editor/1",
        false,
        false,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.resolve-anchor.v1",
        "(str,str,i32,str)->str",
        "widget.editor/1",
        false,
        false,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.schedule-anchor-reveal.v1",
        "(i32,str,str,i32,str,str,i32,i32,i32,i32,str)->bool",
        "widget.editor/1",
        false,
        true,
        Shape::EditorAnchor,
    ),
    s(
        "auto.widget.editor.cancel-anchor-reveal.v1",
        "()->bool",
        "widget.editor/1",
        false,
        true,
        Shape::EditorBool,
    ),
    s(
        "auto.widget.editor.reveal-range.v2",
        "(str,i32,i32,bool)->bool",
        "widget.editor/1",
        false,
        true,
        Shape::EditorBool,
    ),
    s(
        "auto.widget.editor.parse-json.v1",
        "(str)->json",
        "widget.editor/1",
        false,
        false,
        Shape::TextJson,
    ),
    s(
        "auto.widget.dialog.open.v1",
        "(str)->str",
        "widget.host/1",
        false,
        true,
        Shape::TextText,
    ),
    s(
        "auto.widget.dialog.save.v1",
        "(str)->str",
        "widget.host/1",
        false,
        true,
        Shape::TextText,
    ),
    s(
        "auto.widget.editor.edit.v1",
        "(str,i32,i32,str)->bool",
        "widget.editor/1",
        false,
        true,
        Shape::EditorBool,
    ),
    s(
        "auto.widget.editor.delta.v1",
        "(str)->str",
        "widget.editor/1",
        false,
        true,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.load-file.v1",
        "(str,str)->i32",
        "widget.editor/1",
        false,
        true,
        Shape::EditorInt,
    ),
    s(
        "auto.widget.editor.set-cursor.v1",
        "(str,i32,i32)->bool",
        "widget.editor/1",
        false,
        true,
        Shape::EditorBool,
    ),
    s(
        "auto.widget.diff.snapshots.v1",
        "(str,str)->str",
        "widget.editor/1",
        false,
        false,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.ape-outline.v1",
        "(str)->str",
        "widget.editor/1",
        false,
        true,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.ape-state.v1",
        "()->str",
        "widget.editor/1",
        false,
        false,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.ape-action.v1",
        "(str)->str",
        "widget.editor/1",
        false,
        true,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.ape-diff-catalog.v1",
        "()->str",
        "widget.editor/1",
        false,
        false,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.ape-diff.v1",
        "(str,str,i32,str,str,bool)->str",
        "widget.editor/1",
        false,
        true,
        Shape::EditorWideText,
    ),
    s(
        "auto.widget.editor.ape-tab-open.v1",
        "(str,str,str)->str",
        "widget.editor/1",
        false,
        true,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.ape-tab-event.v1",
        "(str,str,str)->str",
        "widget.editor/1",
        false,
        true,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.ape-tab-close.v1",
        "(str)->str",
        "widget.editor/1",
        false,
        true,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.ape-tab-view.v1",
        "(str)->str",
        "widget.editor/1",
        false,
        false,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.ape-task-catalog.v1",
        "()->str",
        "widget.editor/1",
        false,
        false,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.ape-task-run.v1",
        "(str,str,str,str)->str",
        "widget.editor/1",
        false,
        true,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.ape-task-poll.v1",
        "(str,i32)->str",
        "widget.editor/1",
        false,
        true,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.ape-task-cancel.v1",
        "(str)->str",
        "widget.editor/1",
        false,
        true,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.ape-syntax-viewport.v1",
        "(str,i32,i32,str)->str",
        "widget.editor/1",
        false,
        false,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.ape-folding.v1",
        "(str,i32,i32)->str",
        "widget.editor/1",
        false,
        false,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.ape-decorations.v1",
        "(str,i32,i32)->str",
        "widget.editor/1",
        false,
        false,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.ape-lsp-symbols.v1",
        "(str,str)->str",
        "widget.editor/1",
        false,
        true,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.ape-lsp-navigate.v1",
        "(str,str,str,i32,i32)->str",
        "widget.editor/1",
        false,
        true,
        Shape::EditorWideText,
    ),
    s(
        "auto.widget.editor.ape-lsp-format.v1",
        "(str,str,i32,bool)->str",
        "widget.editor/1",
        false,
        true,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.ape-doc-event.v1",
        "(str,str,str)->str",
        "widget.editor/1",
        false,
        true,
        Shape::EditorText,
    ),
    s(
        "auto.widget.scroll.to.v1",
        "(str,str,f32)->bool",
        "widget.host/1",
        false,
        true,
        Shape::EditorBool,
    ),
    s(
        "auto.widget.shell.add-recent.v1",
        "(str)->bool",
        "widget.host/1",
        false,
        true,
        Shape::EditorBool,
    ),
    s(
        "auto.widget.frame.begin-ms.v1",
        "()->i64",
        "widget.host/1",
        false,
        false,
        Shape::EditorI64,
    ),
    s(
        "auto.widget.frame.present-ms.v1",
        "()->i64",
        "widget.host/1",
        false,
        false,
        Shape::EditorI64,
    ),
    s(
        "auto.widget.editor.document-open.v1",
        "(str,str)->bool",
        "widget.editor/1",
        false,
        true,
        Shape::EditorBool,
    ),
    s(
        "auto.widget.editor.document-close.v1",
        "(str)->bool",
        "widget.editor/1",
        false,
        true,
        Shape::EditorBool,
    ),
    s(
        "auto.widget.editor.document-load.v1",
        "(str,str)->str",
        "widget.editor/1",
        false,
        true,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.document-save.v1",
        "(str,str)->str",
        "widget.editor/1",
        false,
        true,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.document-state.v1",
        "(str)->str",
        "widget.editor/1",
        false,
        false,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.disk-stamp.v1",
        "(str)->str",
        "widget.editor/1",
        false,
        false,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.apply-edits.v1",
        "(str,str)->str",
        "widget.editor/1",
        false,
        true,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.draft.v1",
        "(str,str)->str",
        "widget.editor/1",
        false,
        true,
        Shape::EditorText,
    ),
    s(
        "auto.widget.editor.search.v1",
        "(str,str)->str",
        "widget.editor/1",
        false,
        false,
        Shape::EditorText,
    ),
];
const _: () = assert!(SERVICES.len() == DESKTOP_SERVICE_COUNT as usize);

const fn graphics(
    symbol: &'static str,
    sig: &'static str,
    capability: &'static str,
) -> ServiceSpec {
    s(symbol, sig, capability, false, false, Shape::Graphics)
}

/// The id of a host service symbol, or `None` when it is not one.
pub fn service_id(symbol: &str) -> Option<u32> {
    SERVICES
        .iter()
        .position(|s| s.symbol == symbol)
        .map(|i| i as u32)
}

/// These calls already lower as typed logical imports for the AGE host lane.
/// The AC state-root emitter binds them through its table, without DLL imports.
pub(crate) fn asset_service_id(symbol: &str) -> Option<u32> {
    service_id(symbol).filter(|&id| {
        matches!(
            SERVICES[id as usize].shape,
            Shape::AssetIdentity { .. } | Shape::Image2DIdentity
        )
    })
}

pub fn graphics_service_id(symbol: &str) -> Option<u32> {
    service_id(symbol).filter(|&id| SERVICES[id as usize].shape == Shape::Graphics)
}

pub(crate) fn age_service_id(symbol: &str) -> Option<u32> {
    asset_service_id(symbol).or_else(|| graphics_service_id(symbol))
}

/// One argument or result word of a frame.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HostArg {
    /// 0 empty, 1 borrowed text `(ptr, len)`, 2 `i64`, 3 `f64`, 4 `bool`,
    /// 5 borrowed AGE asset identity (64 hex bytes, resource length),
    /// 6 f32 bits in the low word.
    pub kind: u32,
    pub a: u64,
    pub b: u64,
}

/// The call frame: the module fills `argc`/`args`, the host answers
/// `status`/`out`. A borrowed text in `out` lives until the call returns.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct HostFrame {
    pub argc: u32,
    pub status: i32,
    pub args: [HostArg; 4],
    pub out: HostArg,
}

// The lowering stores into the frame by offset; keep them tied to `repr(C)`.
const _: () = {
    assert!(std::mem::offset_of!(HostFrame, argc) == 0);
    assert!(std::mem::offset_of!(HostFrame, status) == 4);
    assert!(std::mem::offset_of!(HostFrame, args) == 8);
    assert!(std::mem::size_of::<HostArg>() == 24);
    assert!(std::mem::offset_of!(HostFrame, out) == 8 + 4 * 24);
    assert!(std::mem::size_of::<HostFrame>() == 8 + 5 * 24);
};
/// `HostFrame`'s size in bytes (the lowering's stack slot).
pub const FRAME_BYTES: u32 = 8 + 5 * 24;
/// `HostArg`'s size in bytes.
pub const ARG_BYTES: u32 = 24;
/// Only the anchor request and desktop services with more than four
/// arguments use the suffix. The output stays at its v1 offset.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct EditorFrame {
    pub base: HostFrame,
    pub extra: [HostArg; 7],
}
pub const EDITOR_MAX_ARGS: usize = 11;
pub const EDITOR_FRAME_BYTES: u32 = FRAME_BYTES + 7 * ARG_BYTES;
const _: () = {
    assert!(std::mem::offset_of!(EditorFrame, base) == 0);
    assert!(std::mem::offset_of!(EditorFrame, extra) == FRAME_BYTES as usize);
    assert!(std::mem::size_of::<EditorFrame>() == EDITOR_FRAME_BYTES as usize);
};

/// Extended asset identity frame for `age.image2d.png.v1`: keeps the exact
/// [`HostFrame`] prefix and appends the positive PNG IHDR extents (`width`,
/// `height`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Image2DFrame {
    pub argc: u32,
    pub status: i32,
    pub args: [HostArg; 4],
    pub out: HostArg,
    pub width: u32,
    pub height: u32,
}

const _: () = {
    assert!(std::mem::offset_of!(Image2DFrame, argc) == 0);
    assert!(std::mem::offset_of!(Image2DFrame, status) == 4);
    assert!(std::mem::offset_of!(Image2DFrame, args) == 8);
    assert!(std::mem::offset_of!(Image2DFrame, out) == 8 + 4 * 24);
    assert!(std::mem::offset_of!(Image2DFrame, width) == 8 + 5 * 24);
    assert!(std::mem::offset_of!(Image2DFrame, height) == 8 + 5 * 24 + 4);
    assert!(std::mem::size_of::<Image2DFrame>() == 8 + 5 * 24 + 8);
};
pub(crate) const IMAGE2D_WIDTH_OFFSET: i32 = std::mem::offset_of!(Image2DFrame, width) as i32;
pub(crate) const IMAGE2D_HEIGHT_OFFSET: i32 = std::mem::offset_of!(Image2DFrame, height) as i32;
pub(crate) const IMAGE2D_FRAME_BYTES: u32 = std::mem::size_of::<Image2DFrame>() as u32;

pub const GRAPHICS_MAX_ARGS: usize = 6;
pub const GRAPHICS_MAX_RESULTS: usize = 8;
pub const GRAPHICS_F32: u32 = 6;

/// Only graphics service IDs use this frame. Asset and legacy IDs keep HostFrame.
/// Result words are i32, f32 bits, or 0/1 bool according to the shared port.
#[repr(C)]
pub struct GraphicsFrame {
    pub argc: u32,
    pub result_count: u32,
    pub args: [HostArg; GRAPHICS_MAX_ARGS],
    pub results: [u32; GRAPHICS_MAX_RESULTS],
}

pub(crate) const GRAPHICS_RESULT_OFFSET: i32 = std::mem::offset_of!(GraphicsFrame, results) as i32;
pub(crate) const GRAPHICS_FRAME_BYTES: u32 = std::mem::size_of::<GraphicsFrame>() as u32;
const _: () = {
    assert!(std::mem::offset_of!(GraphicsFrame, argc) == 0);
    assert!(std::mem::offset_of!(GraphicsFrame, result_count) == 4);
    assert!(std::mem::offset_of!(GraphicsFrame, args) == 8);
};

/// The table the host injects: `call(ctx, service, seq, frame)`.
#[repr(C)]
pub struct HostTable {
    pub abi: u32,
    pub count: u32,
    pub ctx: i64,
    pub call: Option<unsafe extern "system" fn(i64, u32, u32, *mut HostFrame) -> i32>,
}

impl HostTable {
    pub fn new(
        count: u32,
        ctx: i64,
        call: unsafe extern "system" fn(i64, u32, u32, *mut HostFrame) -> i32,
    ) -> Self {
        HostTable {
            abi: TABLE_ABI,
            count,
            ctx,
            call: Some(call),
        }
    }

    pub fn with_assets(
        ctx: i64,
        call: unsafe extern "system" fn(i64, u32, u32, *mut HostFrame) -> i32,
    ) -> Self {
        Self {
            abi: ASSET_TABLE_ABI,
            ..Self::new(ASSET_SERVICE_COUNT, ctx, call)
        }
    }

    pub fn with_graphics(
        ctx: i64,
        call: unsafe extern "system" fn(i64, u32, u32, *mut HostFrame) -> i32,
    ) -> Self {
        Self {
            abi: GRAPHICS_TABLE_ABI,
            ..Self::new(GRAPHICS_SERVICE_COUNT, ctx, call)
        }
    }

    pub fn with_model_assets(
        ctx: i64,
        call: unsafe extern "system" fn(i64, u32, u32, *mut HostFrame) -> i32,
    ) -> Self {
        Self {
            abi: MODEL_TABLE_ABI,
            ..Self::new(MODEL_SERVICE_COUNT, ctx, call)
        }
    }

    pub fn with_image_assets(
        ctx: i64,
        call: unsafe extern "system" fn(i64, u32, u32, *mut HostFrame) -> i32,
    ) -> Self {
        Self {
            abi: IMAGE_TABLE_ABI,
            ..Self::new(IMAGE_SERVICE_COUNT, ctx, call)
        }
    }

    pub fn with_instance_dispatch(
        ctx: i64,
        call: unsafe extern "system" fn(i64, u32, u32, *mut HostFrame) -> i32,
    ) -> Self {
        Self {
            abi: INSTANCE_DISPATCH_TABLE_ABI,
            ..Self::new(INSTANCE_DISPATCH_SERVICE_COUNT, ctx, call)
        }
    }

    pub fn with_widget_process(
        ctx: i64,
        call: unsafe extern "system" fn(i64, u32, u32, *mut HostFrame) -> i32,
    ) -> Self {
        Self {
            abi: WIDGET_PROCESS_TABLE_ABI,
            ..Self::new(EDITOR_SERVICE_START, ctx, call)
        }
    }

    pub fn with_editor(
        ctx: i64,
        call: unsafe extern "system" fn(i64, u32, u32, *mut HostFrame) -> i32,
    ) -> Self {
        Self {
            abi: EDITOR_TABLE_ABI,
            ..Self::new(EDITOR_SERVICE_COUNT, ctx, call)
        }
    }

    pub fn with_dialogs(
        ctx: i64,
        call: unsafe extern "system" fn(i64, u32, u32, *mut HostFrame) -> i32,
    ) -> Self {
        Self {
            abi: DIALOG_TABLE_ABI,
            ..Self::new(DIALOG_SERVICE_COUNT, ctx, call)
        }
    }

    pub fn with_desktop(
        ctx: i64,
        call: unsafe extern "system" fn(i64, u32, u32, *mut HostFrame) -> i32,
    ) -> Self {
        Self {
            abi: DESKTOP_TABLE_ABI,
            ..Self::new(DESKTOP_SERVICE_COUNT, ctx, call)
        }
    }
}

/// What a module needs from the host, derived from its MIR.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Profile {
    /// Catalog ids of the services the module's code touches, ascending.
    pub services: Vec<u32>,
    /// The functions that can reach a pending call, each under every name
    /// a call site can import it by: the export symbol (`ac8.<axis>.<name>`)
    /// and the link name (`fn:<name>`).
    pub suspend_symbols: BTreeSet<String>,
}

impl Profile {
    pub fn uses_host(&self) -> bool {
        !self.services.is_empty()
    }
    pub fn uses_assets(&self) -> bool {
        self.services.iter().any(|&id| {
            matches!(
                SERVICES[id as usize].shape,
                Shape::AssetIdentity { .. } | Shape::Image2DIdentity
            )
        })
    }
    pub fn uses_graphics(&self) -> bool {
        self.services
            .iter()
            .any(|&id| SERVICES[id as usize].shape == Shape::Graphics)
    }

    pub fn table_contract(&self) -> (u32, u32, &'static str) {
        if self.services.iter().any(|&id| id >= DIALOG_SERVICE_COUNT) {
            (DESKTOP_TABLE_ABI, DESKTOP_SERVICE_COUNT, DESKTOP_TABLE_ABI_NAME)
        } else if self.services.iter().any(|&id| id >= EDITOR_SERVICE_COUNT) {
            (DIALOG_TABLE_ABI, DIALOG_SERVICE_COUNT, DIALOG_TABLE_ABI_NAME)
        } else if self.services.iter().any(|&id| id >= EDITOR_SERVICE_START) {
            (EDITOR_TABLE_ABI, EDITOR_SERVICE_COUNT, EDITOR_TABLE_ABI_NAME)
        } else if self.services.iter().any(|&id| id >= WIDGET_PROCESS_SERVICE_COUNT) {
            (
                WIDGET_PROCESS_TABLE_ABI,
                EDITOR_SERVICE_START,
                WIDGET_PROCESS_TABLE_ABI_NAME,
            )
        } else if self.services.iter().any(|&id| id >= IMAGE_SERVICE_COUNT) {
            (
                INSTANCE_DISPATCH_TABLE_ABI,
                INSTANCE_DISPATCH_SERVICE_COUNT,
                INSTANCE_DISPATCH_TABLE_ABI_NAME,
            )
        } else if self.services.iter().any(|&id| id >= MODEL_SERVICE_COUNT) {
            (IMAGE_TABLE_ABI, IMAGE_SERVICE_COUNT, IMAGE_TABLE_ABI_NAME)
        } else if self.services.iter().any(|&id| id >= GRAPHICS_SERVICE_COUNT) {
            (MODEL_TABLE_ABI, MODEL_SERVICE_COUNT, MODEL_TABLE_ABI_NAME)
        } else if self.uses_graphics() {
            (
                GRAPHICS_TABLE_ABI,
                GRAPHICS_SERVICE_COUNT,
                GRAPHICS_TABLE_ABI_NAME,
            )
        } else if self.uses_assets() {
            (ASSET_TABLE_ABI, ASSET_SERVICE_COUNT, ASSET_TABLE_ABI_NAME)
        } else {
            (TABLE_ABI, LEGACY_SERVICE_COUNT, LEGACY_TABLE_ABI_NAME)
        }
    }
    pub fn suspends(&self) -> bool {
        !self.suspend_symbols.is_empty()
    }
    /// The receipt's `host_services[]`.
    pub fn receipt_services(&self, module: &MirModule) -> Vec<HostServiceReceipt> {
        self.services
            .iter()
            .map(|id| {
                let spec = &SERVICES[*id as usize];
                HostServiceReceipt {
                    symbol: spec.symbol.to_string(),
                    sig: spec.sig.to_string(),
                    capability: module
                        .host_imports
                        .iter()
                        .find(|h| h.symbol == spec.symbol)
                        .map(|h| h.capability.clone())
                        .unwrap_or_else(|| spec.capability.to_string()),
                    suspend: spec.suspend,
                }
            })
            .collect()
    }
}

/// One `host_services[]` receipt row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostServiceReceipt {
    pub symbol: String,
    pub sig: String,
    pub capability: String,
    pub suspend: bool,
}

// The static lane emits every checked function. Collect all uncovered
// platform calls before starting per-function Cranelift emission. Console,
// storage and time are implemented directly in lower.rs, without a host.
pub(crate) fn unsupported_widget_calls(module: &MirModule) -> BTreeSet<&str> {
    module.funcs.iter()
        .flat_map(|func| &func.blocks)
        .flat_map(|block| &block.instrs)
        .filter_map(|op| match op {
            MirInstr::PlatformCall { host, .. } => module.host_imports.get(*host as usize),
            _ => None,
        })
        .map(|import| import.symbol.as_str())
        .filter(|&symbol| {
            symbol.starts_with("auto.widget.")
                && !matches!(symbol,
                    "auto.widget.storage.get.v1" | "auto.widget.storage.set.v1"
                    | "auto.widget.console.log.v1" | "auto.widget.console.lines.v1"
                    | "auto.widget.console.clear.v1" | "auto.widget.time.now-sec.v1"
                )
                && !service_id(symbol).is_some_and(|id| !SERVICES[id as usize].suspend)
        })
        .collect()
}

/// Derive the profile: the touched services, and the functions that reach
/// a suspendable call (directly, or through a chain of calls).
pub fn profile(module: &MirModule) -> Profile {
    let mut services = BTreeSet::new();
    let mut direct = BTreeSet::new();
    let mut callers: Vec<(usize, usize)> = Vec::new();
    let name_of =
        |target: usize| crate::symbols::function_symbol(&module.owner, &module.funcs[target].name);
    for (fi, f) in module.funcs.iter().enumerate() {
        for b in &f.blocks {
            for i in &b.instrs {
                let service = match i {
                    MirInstr::HttpCall { host, .. } | MirInstr::PlatformCall { host, .. } => module
                        .host_imports
                        .get(*host as usize)
                        .and_then(|spec| service_id(&spec.symbol)),
                    MirInstr::Call {
                        callee: CalleeRef::Import(import),
                        ..
                    } => module
                        .imports
                        .get(*import as usize)
                        .and_then(|spec| age_service_id(&spec.symbol)),
                    MirInstr::Call { callee, .. } | MirInstr::CreateClosure { callee, .. } => {
                        if let CalleeRef::Func(t) = callee {
                            callers.push((fi, *t as usize));
                        }
                        continue;
                    }
                    _ => continue,
                };
                if let Some(id) = service {
                    services.insert(id);
                    if SERVICES[id as usize].suspend {
                        direct.insert(name_of(fi));
                    }
                }
            }
        }
    }
    // Reverse reachability from the direct suspenders.
    let mut suspend = direct.clone();
    let mut changed = true;
    while changed {
        changed = false;
        for &(caller, callee) in &callers {
            let callee_symbol = name_of(callee);
            if suspend.contains(&callee_symbol) {
                let caller_symbol = name_of(caller);
                if suspend.insert(caller_symbol) {
                    changed = true;
                }
            }
        }
    }
    // The call sites of a split unit import a callee by its link name.
    let by_name: Vec<(String, String)> = module
        .funcs
        .iter()
        .map(|f| {
            (
                name_of(
                    module
                        .funcs
                        .iter()
                        .position(|g| std::ptr::eq(g, f))
                        .unwrap_or(0),
                ),
                f.name.clone(),
            )
        })
        .collect();
    for (symbol, name) in by_name {
        if suspend.contains(&symbol) {
            suspend.insert(format!("fn:{name}"));
        }
    }
    Profile {
        services: services.into_iter().collect(),
        suspend_symbols: suspend,
    }
}

thread_local! {
    // The root build sets it for the duration of unit emission: the
    // lowering of one function-unit cannot see the other units.
    static CONTEXT: std::cell::RefCell<Option<(Profile, u32, bool)>> =
        const { std::cell::RefCell::new(None) };
}

/// Run `f` with `profile` as the host context of the stateful lowering.
///
/// `host_off` is the host region's offset in the MODULE's root layout (0
/// when the module has no table). The lowering of one function-unit must
/// not derive it from the unit: a unit holds one function, so its queue
/// capacity — and everything placed after the queue — can differ.
pub fn with_context<R>(profile: &Profile, host_off: u32, f: impl FnOnce() -> R) -> R {
    with_snapshot_context(profile, host_off, false, f)
}

pub(crate) fn with_snapshot_context<R>(
    profile: &Profile,
    host_off: u32,
    lists: bool,
    f: impl FnOnce() -> R,
) -> R {
    struct Reset(Option<(Profile, u32, bool)>);
    impl Drop for Reset {
        fn drop(&mut self) {
            CONTEXT.with(|c| c.replace(self.0.take()));
        }
    }
    let _reset = Reset(CONTEXT.with(|c| c.replace(Some((profile.clone(), host_off, lists)))));
    f()
}

pub(crate) fn list_snapshots() -> bool {
    CONTEXT.with(|c| {
        c.borrow()
            .as_ref()
            .is_some_and(|(p, _, lists)| p.uses_host() || *lists)
    })
}

/// Whether the export `symbol` can reach a pending call under the current
/// context (false outside a root build, where no table exists).
pub fn symbol_suspends(symbol: &str) -> bool {
    CONTEXT.with(|c| {
        c.borrow()
            .as_ref()
            .is_some_and(|(p, _, _)| p.suspend_symbols.contains(symbol))
    })
}

/// Whether the current context carries a host table at all.
pub fn host_present() -> bool {
    CONTEXT.with(|c| c.borrow().as_ref().is_some_and(|(p, _, _)| p.uses_host()))
}

/// The host region's offset in the module's root layout under the current
/// context (`None` outside a root build).
pub fn host_offset() -> Option<u32> {
    CONTEXT.with(|c| c.borrow().as_ref().map(|(_, offset, _)| *offset))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_lists_need_retirement_without_a_host_table() {
        let empty = Profile::default();
        assert!(!list_snapshots());
        with_snapshot_context(&empty, 0, true, || {
            assert!(!host_present());
            assert!(list_snapshots());
            with_context(&empty, 0, || assert!(!list_snapshots()));
            assert!(list_snapshots());
        });
        assert!(!list_snapshots());
    }

    #[test]
    fn table_contract_preserves_legacy_tiers_and_admits_image2d_table_v5() {
        let legacy = Profile {
            services: vec![service_id("auto.widget.editor.cursor-line.v1").unwrap()],
            ..Default::default()
        };
        assert_eq!(
            legacy.table_contract(),
            (TABLE_ABI, LEGACY_SERVICE_COUNT, LEGACY_TABLE_ABI_NAME)
        );

        let asset = Profile {
            services: vec![service_id("age.map2d.load.v1").unwrap()],
            ..Default::default()
        };
        assert_eq!(
            asset.table_contract(),
            (ASSET_TABLE_ABI, ASSET_SERVICE_COUNT, ASSET_TABLE_ABI_NAME)
        );

        let gfx = Profile {
            services: vec![service_id("age.query2d.sweep.v1").unwrap()],
            ..Default::default()
        };
        assert_eq!(
            gfx.table_contract(),
            (
                GRAPHICS_TABLE_ABI,
                GRAPHICS_SERVICE_COUNT,
                GRAPHICS_TABLE_ABI_NAME
            )
        );

        let model = Profile {
            services: vec![service_id("age.model3d.glb.v1").unwrap()],
            ..Default::default()
        };
        assert_eq!(
            model.table_contract(),
            (MODEL_TABLE_ABI, MODEL_SERVICE_COUNT, MODEL_TABLE_ABI_NAME)
        );

        let png_id = service_id("age.image2d.png.v1").expect("image2d.png registered");
        assert_eq!(asset_service_id("age.image2d.png.v1"), Some(png_id));
        assert_eq!(age_service_id("age.image2d.png.v1"), Some(png_id));
        assert_eq!(graphics_service_id("age.image2d.png.v1"), None);
        assert_eq!(SERVICES[png_id as usize].sig, "(str)->Image2D");
        assert_eq!(SERVICES[png_id as usize].capability, "age2d.sprite");
        assert!(!SERVICES[png_id as usize].suspend);

        let image = Profile {
            services: vec![service_id("age.query2d.sweep.v1").unwrap(), png_id],
            ..Default::default()
        };
        assert!(image.uses_assets());
        assert!(image.uses_graphics());
        assert_eq!(
            image.table_contract(),
            (IMAGE_TABLE_ABI, IMAGE_SERVICE_COUNT, IMAGE_TABLE_ABI_NAME)
        );
        let exit_id = service_id("auto.widget.process.exit.v1").expect("process.exit registered");
        let proc_profile = Profile {
            services: vec![exit_id],
            ..Default::default()
        };
        assert_eq!(
            proc_profile.table_contract(),
            (
                WIDGET_PROCESS_TABLE_ABI,
                EDITOR_SERVICE_START,
                WIDGET_PROCESS_TABLE_ABI_NAME
            )
        );


        let dispatch_id =
            service_id("age.instance.dispatch.v1").expect("instance.dispatch registered");
        assert_eq!(dispatch_id, IMAGE_SERVICE_COUNT);
        assert_eq!(
            graphics_service_id("age.instance.dispatch.v1"),
            Some(dispatch_id)
        );
        assert_eq!(
            age_service_id("age.instance.dispatch.v1"),
            Some(dispatch_id)
        );
        assert_eq!(asset_service_id("age.instance.dispatch.v1"), None);
        assert_eq!(SERVICES[dispatch_id as usize].sig, "(i32,str)->i32");
        assert_eq!(SERVICES[dispatch_id as usize].capability, "age2d.scene");
        assert!(!SERVICES[dispatch_id as usize].suspend);

        let touch = Profile {
            services: vec![
                service_id("age.query2d.sweep.v1").unwrap(),
                png_id,
                dispatch_id,
            ],
            ..Default::default()
        };
        assert!(touch.uses_assets());
        assert!(touch.uses_graphics());
        assert_eq!(
            touch.table_contract(),
            (
                INSTANCE_DISPATCH_TABLE_ABI,
                INSTANCE_DISPATCH_SERVICE_COUNT,
                INSTANCE_DISPATCH_TABLE_ABI_NAME
            )
        );
    }

    #[test]
    fn desktop_services_have_stable_ids_and_matching_source_signatures() {
        use ace_core::source::{resolve::VT, widget_host_ops};

        let types = |vt: VT| match vt {
            VT::Str | VT::StrOwned => "str",
            VT::I32 => "i32",
            VT::I64 => "i64",
            VT::F32 => "f32",
            VT::Bool => "bool",
            VT::Dyn => "json",
            _ => panic!("unrepresentable desktop service type"),
        };
        let expected = [
            "editor.view-snapshot.v1",
            "editor.view-restore.v1",
            "editor.focus.v1",
            "editor.read-mode-copy.v1",
            "editor.read-mode-select-all.v1",
            "editor.get-selection.v1",
            "editor.set-find-highlights.v1",
            "editor.replace-range.v1",
            "editor.replace-batch.v1",
            "editor.extract-outline.v1",
            "editor.resolve-anchor.v1",
            "editor.schedule-anchor-reveal.v1",
            "editor.cancel-anchor-reveal.v1",
            "editor.reveal-range.v2",
            "editor.parse-json.v1",
            "dialog.open.v1",
            "dialog.save.v1",
            "editor.edit.v1",
            "editor.delta.v1",
            "editor.load-file.v1",
            "editor.set-cursor.v1",
            "diff.snapshots.v1",
            "editor.ape-outline.v1",
            "editor.ape-state.v1",
            "editor.ape-action.v1",
            "editor.ape-diff-catalog.v1",
            "editor.ape-diff.v1",
            "editor.ape-tab-open.v1",
            "editor.ape-tab-event.v1",
            "editor.ape-tab-close.v1",
            "editor.ape-tab-view.v1",
            "editor.ape-task-catalog.v1",
            "editor.ape-task-run.v1",
            "editor.ape-task-poll.v1",
            "editor.ape-task-cancel.v1",
            "editor.ape-syntax-viewport.v1",
            "editor.ape-folding.v1",
            "editor.ape-decorations.v1",
            "editor.ape-lsp-symbols.v1",
            "editor.ape-lsp-navigate.v1",
            "editor.ape-lsp-format.v1",
            "editor.ape-doc-event.v1",
            "scroll.to.v1",
            "shell.add-recent.v1",
            "frame.begin-ms.v1",
            "frame.present-ms.v1",
            "editor.document-open.v1",
            "editor.document-close.v1",
            "editor.document-load.v1",
            "editor.document-save.v1",
            "editor.document-state.v1",
            "editor.disk-stamp.v1",
            "editor.apply-edits.v1",
            "editor.draft.v1",
            "editor.search.v1",
        ];
        for (index, suffix) in expected.iter().enumerate() {
            let id = 49 + index as u32;
            let symbol = format!("auto.widget.{suffix}");
            assert_eq!(service_id(&symbol), Some(id));
            assert_eq!(age_service_id(&symbol), None);
            let spec = &SERVICES[id as usize];
            let op = widget_host_ops::by_symbol(&symbol).unwrap();
            let args = op.params.iter().copied().map(types).collect::<Vec<_>>();
            assert_eq!(spec.sig, format!("({})->{}", args.join(","), types(op.result)));
            assert_eq!(spec.capability, op.capability);
            assert!(!spec.suspend);
            let profile = Profile { services: vec![id], ..Default::default() };
            let tier = if id < 64 {
                (8, 64, "ac.host.table/8")
            } else if id < 66 {
                assert!(spec.effect);
                (9, 66, "ac.host.table/9")
            } else {
                (10, 104, "ac.host.table/10")
            };
            assert_eq!(profile.table_contract(), tier);
            let max_args = if id == 60 {
                assert_eq!(spec.shape, Shape::EditorAnchor);
                EDITOR_MAX_ARGS
            } else if matches!(id, 75 | 88) {
                assert_eq!(spec.shape, Shape::EditorWideText);
                EDITOR_MAX_ARGS
            } else {
                4
            };
            assert!(op.params.len() <= max_args);
        }
        assert_eq!(EDITOR_FRAME_BYTES, 296);
        assert!(service_id("auto.widget.dialog.delete.v1").is_none());
    }

    #[test]
    fn editor_range_signatures_are_disjoint() {
        use ace_core::source::{resolve::VT, widget_host_ops::lookup_callee};

        let get = |args| lookup_callee("code_editor_reveal_range", args).map(|op| op.symbol);
        assert_eq!(get(&[VT::Str, VT::Str]), Some("auto.widget.editor.reveal-range.v1"));
        assert_eq!(
            get(&[VT::StrOwned, VT::I32, VT::I32, VT::Bool]),
            Some("auto.widget.editor.reveal-range.v2")
        );
        assert_eq!(get(&[VT::Str, VT::I32, VT::I32, VT::I32]), None);
        assert!(lookup_callee("dialog_open", &[]).is_none());
        assert!(lookup_callee("dialog_save", &[VT::I32]).is_none());
    }
}
