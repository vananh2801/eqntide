"""Exercise native batch entry points with isolated tools on Windows CI."""

import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]


@unittest.skipUnless(sys.platform == 'win32', 'Native cmd.exe entry points')
class WindowsDevScripts(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.base = Path(self.temporary.name)
        self.checkout = self.base / 'checkout with spaces'
        (self.checkout / 'tests/wps').mkdir(parents=True)
        self.runner = self.checkout / 'tests/run_all.bat'
        shutil.copy2(ROOT / 'tests/run_all.bat', self.runner)
        visual = self.checkout / 'target/test_exports/visual'
        visual.mkdir(parents=True)
        (visual / 'sample.png').write_bytes(b'placeholder')
        self.tools = self.base / 'fake tools'
        self.tools.mkdir()
        self.log = self.base / 'commands.log'
        self.env = dict(os.environ, PATH=str(self.tools) + os.pathsep + os.environ['PATH'],
                        EQNTIDE_COMMAND_LOG=str(self.log), EQNTIDE_FAIL_TOOL='', EQNTIDE_FAKE_PY_MISSING='')
        for name in ('cargo', 'py', 'python', 'node', 'npm'):
            (self.tools / f'{name}.bat').write_text(
                '@echo off\n'
                f'>>"%EQNTIDE_COMMAND_LOG%" echo {name}^|%*^|%CD%\n'
                'if "%~2"=="--version" (\n'
                '    if "%EQNTIDE_FAKE_PY_MISSING%"=="1" exit /b 1\n'
                '    exit /b 0\n'
                ')\n'
                f'if "%EQNTIDE_FAIL_TOOL%"=="{name}" exit /b 7\n'
                'exit /b 0\n'
            )

    def run_batch(self, script, arguments):
        command = f'"{os.environ.get("COMSPEC", "cmd.exe")}" /d /s /c ""{script}" {subprocess.list2cmdline(arguments)}"'
        return subprocess.run(command, cwd=self.base, env=self.env, capture_output=True, text=True, timeout=30)

    def commands(self):
        return [line.split('|') for line in self.log.read_text().splitlines()]

    def test_runner_modes_and_command_paths(self):
        for arguments, cargo_count in (([], 2), (['--quick'], 1), (['--visual'], 1)):
            with self.subTest(arguments=arguments):
                self.log.unlink(missing_ok=True)
                result = self.run_batch(self.runner, arguments)
                self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                commands = self.commands()
                cargo = [args for tool, args, _cwd in commands if tool == 'cargo']
                self.assertEqual(len(cargo), cargo_count)
                self.assertTrue(all('--locked' in args for args in cargo))
                self.assertTrue(all(Path(cwd) == self.checkout for _tool, _args, cwd in commands))
                if arguments == ['--visual']:
                    self.assertEqual(len(commands), 1)
                    self.assertIn('--ignored', cargo[0])
                    self.assertIn('sample.png', result.stdout)
                else:
                    if arguments == []:
                        self.assertIn('--ignored', cargo[1])
                    self.assertTrue(any(tool == 'py' and '-m unittest discover' in args for tool, args, _cwd in commands))
                    node = [args for tool, args, _cwd in commands if tool == 'node']
                    self.assertEqual(node, ['scripts/checks/check_addin_scripts.js'])
                    npm = [args for tool, args, _cwd in commands if tool == 'npm']
                    self.assertEqual(npm, ['ci --prefix tests/wps', 'test --prefix tests/wps'])

    def test_runner_stops_on_failure_and_preserves_exit_code(self):
        for tool in ('cargo', 'py', 'node', 'npm'):
            with self.subTest(tool=tool):
                self.log.unlink(missing_ok=True)
                self.env['EQNTIDE_FAIL_TOOL'] = tool
                result = self.run_batch(self.runner, ['--quick'])
                self.assertEqual(result.returncode, 7, result.stdout + result.stderr)
                self.assertEqual(self.commands()[-1][0], tool)

    def test_runner_falls_back_to_python_and_reuses_node_modules(self):
        self.env['EQNTIDE_FAKE_PY_MISSING'] = '1'
        (self.checkout / 'tests/wps/node_modules').mkdir()
        result = self.run_batch(self.runner, ['--quick'])
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        commands = self.commands()
        self.assertTrue(any(tool == 'python' and '-m unittest discover' in args for tool, args, _cwd in commands))
        self.assertFalse(any(tool == 'npm' and args.startswith('ci ') for tool, args, _cwd in commands))

    def test_bridge_wrapper_forwards_arguments_and_exit_code(self):
        wrapper = self.checkout / 'install-bridge-startup.bat'
        shutil.copy2(ROOT / 'scripts/install/install-bridge-startup.bat', wrapper)
        wrapper.with_suffix('.ps1').write_text(
            'param([switch]$Stop)\nif (!$Stop) { exit 2 }\nWrite-Output "Forwarded Stop"\nexit 7\n'
        )
        result = self.run_batch(wrapper, ['-Stop'])
        self.assertEqual(result.returncode, 7, result.stdout + result.stderr)
        self.assertIn('Forwarded Stop', result.stdout)


if __name__ == '__main__':
    unittest.main()
