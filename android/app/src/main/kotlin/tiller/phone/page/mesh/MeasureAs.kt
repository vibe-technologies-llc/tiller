package tiller.phone.page.mesh

import uniffi.tiller_mobile.PrinterAction
import uniffi.tiller_mobile.PrinterMeshDeed

fun measureAs(usual: PrinterAction, typed: String): PrinterAction {
    val deed = (usual as? PrinterAction.Mesh)?.deed as? PrinterMeshDeed.Measure

    return if (deed == null || typed.isBlank()) usual else PrinterAction.Mesh(deed.copy(profile = typed))
}
