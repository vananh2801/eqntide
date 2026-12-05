"""Common MS-OVBA PROJECT and directory views without changing host modules or references."""


def configure_project_views(project_display_name):
    """Install matching metadata serializers for the requested project identity."""
    import binascii
    from ms_ovba.Models.Fields.idSizeField import IdSizeField
    from ms_ovba.Models.Fields.doubleEncodedString import DoubleEncodedString
    from ms_ovba.Models.Fields.packed_data import PackedData
    from ms_ovba.Views.dirStream import DirStream
    from ms_ovba.Views.project import Project
    from ms_ovba_crypto import MsOvbaCrypto

    # Patch Project.__str__ to emit MS-OVBA compliant PROJECT stream.
    # References belong strictly in VBA/dir, NOT in the PROJECT stream.
    def patched_project_str(self):
        project = self._project
        project_id = project.project_id
        result = [f'ID="{project_id}"']
        for module in project.modules:
            result += [module.to_project_module_string()]
        result += ['HelpFile=""']
        result += [f'Name="{project_display_name}"']
        result += ['HelpContextID="' + str(project.help_context_id) + '"']
        result += ['VersionCompatible32="393222000"']
        for name, value in self.attributes.items():
            result += [f'{name}="{value}"']
        cmg = MsOvbaCrypto.encrypt(project_id, project.protection_state)
        dpb = MsOvbaCrypto.encrypt(project_id, project.password)
        gc = MsOvbaCrypto.encrypt(project_id, project.visibility_state)
        result += [f'CMG="{binascii.hexlify(cmg).upper().decode("ascii")}"']
        result += [f'DPB="{binascii.hexlify(dpb).upper().decode("ascii")}"']
        result += [f'GC="{binascii.hexlify(gc).upper().decode("ascii")}"']
        result += ['']
        result += ['[Host Extender Info]']
        result += [self.hostExtenderInfo]
        result += ['']
        result += ['[Workspace]']
        for module in project.modules:
            result += [f'{module.modName.value}=0, 0, 0, 0, C']
        result += ['']
        return "\r\n".join(result)

    Project.__str__ = patched_project_str

    # Patch DirStream to use project_display_name instead of hardcoded "VBAProject"
    def patched_dir_load_information(self):
        codepage = 0x04E4
        syskind = IdSizeField(1, 4, 3)  # 64-bit Windows
        compat_version = IdSizeField(74, 4, 3)
        lcid = IdSizeField(2, 4, 0x0409)
        lcid_invoke = IdSizeField(20, 4, 0x0409)
        codepage_record = IdSizeField(3, 2, codepage)
        project_name = IdSizeField(4, len(project_display_name), project_display_name)
        docstring = DoubleEncodedString([5, 0x0040], "")
        helpfile = DoubleEncodedString([6, 0x003D], "")
        help_context = IdSizeField(7, 4, self._project.help_context_id)
        lib_flags = IdSizeField(8, 4, 0)
        version = IdSizeField(9, 4, 0x65BE0257)
        minor_version = PackedData("H", 17)
        constants = DoubleEncodedString([12, 0x003C], "")

        information = [syskind]
        if self._include_compat:
            information.append(compat_version)
        information.extend([
            lcid,
            lcid_invoke,
            codepage_record,
            project_name,
            docstring,
            helpfile,
            help_context,
            lib_flags,
            version,
            minor_version,
            constants,
        ])
        return information

    DirStream._load_information = patched_dir_load_information
