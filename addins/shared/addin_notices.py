"""Assemble the same standalone notices for the Office and WPS add-ins."""


def addin_notices(root):
    """Include the current grant, full GPL and separately identified MIT notices."""
    return b"\n".join((
        (root / "addins/LICENSE").read_bytes(),
        (root / "LICENSE").read_bytes(),
        b"Historical EqnTide add-in grant through v1.18.0",
        (root / "addins/LICENSE-MIT").read_bytes(),
        b"Tabler Icons",
        (root / "assets/icons/sources/tabler/LICENSE.txt").read_bytes(),
    ))
