use crate::debugflags;
use crate::decode;
use crate::meta;
use crate::model::*;
use egui::{ColorImage, Rect, TextureHandle, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};

include!("cfg.rs");
include!("snap.rs");
include!("act.rs");
include!("state.rs");
include!("scan.rs");
include!("fileid.rs");
