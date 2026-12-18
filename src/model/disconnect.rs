//! What a Bluetooth disconnection reason code means.

/// Human description of an HCI disconnect reason.
#[must_use]
pub const fn reason_text(reason: u8) -> &'static str {
    match reason {
        0x08 => "señal perdida (tiempo de supervisión agotado)",
        0x13 => "el control cortó la conexión",
        0x15 => "el control se apagó",
        0x14 => "el control se quedó sin recursos",
        0x16 => "la PC cortó la conexión",
        0x22 => "el control dejó de responder (LL timeout)",
        0x28 => "error de sincronización de canal (instant passed)",
        0x3b => "parámetros de conexión rechazados",
        0x3d => "error de integridad (MIC failure)",
        0x3e => "no se pudo establecer la conexión",
        _ => "motivo desconocido",
    }
}
