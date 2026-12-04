@echo off
setlocal
pushd "%~dp0.." || exit /b 1

set "EQNTIDE_TEST_MODE=all"
if "%~1"=="--quick" set "EQNTIDE_TEST_MODE=quick"
if "%~1"=="--visual" set "EQNTIDE_TEST_MODE=visual"
echo [EqnTide Test Runner] mode=%EQNTIDE_TEST_MODE%
if "%EQNTIDE_TEST_MODE%"=="visual" goto visual

echo [1/5] Workspace unit and library tests
call cargo test --workspace --all-targets --locked
if errorlevel 1 goto failed

echo [2/5] Conversion matrix and cross-conversion integration tests
call cargo test --test conversion_matrix --test cross_conversion --locked
if errorlevel 1 goto failed

if "%EQNTIDE_TEST_MODE%"=="all" (
    echo [3/5] Format export verification and visual layout sheets
    call cargo test --test export_verification --locked -- --nocapture
    if errorlevel 1 goto failed
)

echo [4/5] Python packaging and Word/PowerPoint VBA tests
call py -3 --version >nul 2>&1
if not errorlevel 1 (
    set "EQNTIDE_TEST_PYTHON=py -3"
    goto python_tests
)
call python --version >nul 2>&1
if not errorlevel 1 (
    set "EQNTIDE_TEST_PYTHON=python"
    goto python_tests
)
echo Python 3.11+ is required. Install Python and add it to PATH. 1>&2
popd
exit /b 1

:python_tests
call %EQNTIDE_TEST_PYTHON% -m unittest discover -s tests/python -p "test_*.py" -v
if errorlevel 1 goto failed

echo [5/5] WPS add-in syntax and Node.js regression tests
call node --check addins/wps-docs/main.js
if errorlevel 1 goto failed
call node --check addins/wps-slides/main.js
if errorlevel 1 goto failed
if exist "tests\wps\node_modules\" goto wps_tests
call npm ci --prefix tests/wps
if errorlevel 1 goto failed

:wps_tests
call npm test --prefix tests/wps
if errorlevel 1 goto failed
echo All selected EqnTide test suites PASSED.
goto success

:visual
call cargo test --test export_verification --locked -- --nocapture
if errorlevel 1 goto failed
echo Visual PNGs ready under: target\test_exports\visual\
dir /b "target\test_exports\visual\*.png"
echo Index: target\test_exports\visual\INDEX.md
goto success

:failed
set "EQNTIDE_TEST_EXIT=%errorlevel%"
popd
exit /b %EQNTIDE_TEST_EXIT%

:success
popd
exit /b 0
