$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
python -m venv .venv
if($LASTEXITCODE){throw 'Python'}
& ./.venv/Scripts/python.exe -m pip install -r requirements.txt
if($LASTEXITCODE){throw 'Dependencies'}
& ./.venv/Scripts/python.exe -m uvicorn server:app --host 127.0.0.1 --port 8765 --no-access-log --no-proxy-headers