@echo off
setlocal EnableExtensions EnableDelayedExpansion
rem ======================================================================
rem  sdh の通しの性能測定（ダブルクリックで起動）
rem
rem  コンテナ（Docker）の中で、普段の Claude の設定の無い、きれいな環境で流す。
rem  結果は evals\flow\results\ に残し、同じ場面の前回の結果と比べて表示する。
rem  使うもの：Docker Desktop と、次のどちらか
rem    - claude setup-token で作ったトークン（環境変数 CLAUDE_CODE_OAUTH_TOKEN。サブスクリプションの利用枠を使う）
rem    - Anthropic の API キー（環境変数 ANTHROPIC_API_KEY。利用料がかかる）
rem  注意：回数とやり取りの上限で、使う量を決める。
rem
rem  このファイルは Shift_JIS・CRLF で保存する（cmd が日本語と行を読み違えないため）。
rem ======================================================================
title sdh 性能測定
cd /d "%~dp0..\.."
set "ROOT=%CD%"
set "RESULTS=%ROOT%\evals\flow\results"
set "IMAGE=sdh-eval"

rem ---- 既定値（Enter だけで使う値）。いつも変えるなら、ここを書き換える ----
set "SCENARIO=ordering"
set "RUNS=1"
set "MAXTURNS=40"
set "MODEL="
set "CLAUDE_CODE_VERSION=latest"

echo.
echo ===== sdh の通しの性能測定 =====
echo.

where docker >nul 2>nul
if errorlevel 1 (
  echo Docker が見つかりません。Docker Desktop を入れてください。
  goto :end
)
docker info >nul 2>nul
if errorlevel 1 (
  echo Docker が起動していません。Docker Desktop を起動してから、もう一度ダブルクリックしてください。
  goto :end
)

if defined CLAUDE_CODE_OAUTH_TOKEN goto :auth_ok
if defined ANTHROPIC_API_KEY goto :auth_ok
echo 認証の情報がありません。claude setup-token で作ったトークンか、API キーを貼り付けてください。
set "SECRET="
set /p "SECRET=トークンか API キー: "
if not defined SECRET goto :end
rem トークンは sk-ant-oat、API キーは sk-ant-api で始まる
set "VARNAME=ANTHROPIC_API_KEY"
if /i "!SECRET:~0,10!"=="sk-ant-oat" set "VARNAME=CLAUDE_CODE_OAUTH_TOKEN"
set "!VARNAME!=!SECRET!"
set "SAVE=n"
set /p "SAVE=次回のために、Windows の利用者の環境変数 !VARNAME! に保存しますか？ [y/N]: "
if /i "!SAVE!"=="y" (
  setx !VARNAME! "!SECRET!" >nul
  echo 保存しました。次回からは聞きません。
)
set "SECRET="
echo.
:auth_ok

echo 場面の一覧：
for /d %%d in ("!ROOT!\evals\flow\scenarios\*") do echo   %%~nxd
echo.
echo 何も入れずに Enter を押すと、[ ] の中の値を使います。
set /p "SCENARIO=場面 [!SCENARIO!]: "
if not exist "!ROOT!\evals\flow\scenarios\!SCENARIO!\task.md" (
  echo 場面 !SCENARIO! がありません。
  goto :end
)
set /p "RUNS=回数 [!RUNS!]: "
set /p "MAXTURNS=1 回あたりのやり取りの上限 [!MAXTURNS!]: "
set /p "MODEL=モデル（空なら Claude Code の既定） [!MODEL!]: "

for /f %%t in ('powershell -NoProfile -Command "Get-Date -Format yyyyMMdd-HHmmss"') do set "TS=%%t"
set "NAME=!TS!-!SCENARIO!"
if not exist "!RESULTS!" mkdir "!RESULTS!"
set "MODELARG="
if defined MODEL set "MODELARG=--model !MODEL!"

echo.
echo [1/3] コンテナを作っています。初回は数分かかります。
docker build -t !IMAGE! --build-arg CLAUDE_CODE_VERSION=!CLAUDE_CODE_VERSION! -f evals\flow\Dockerfile .
if errorlevel 1 (
  echo コンテナを作れませんでした。上の表示を確かめてください。
  goto :end
)

echo.
echo [2/3] 測定しています。1 回で数十分かかることがあります。1 回終わるごとに、結果の 1 行が出ます。
docker run --rm -e ANTHROPIC_API_KEY -e CLAUDE_CODE_OAUTH_TOKEN -v "!RESULTS!:/work/evals/flow/results" !IMAGE! --scenario evals/flow/scenarios/!SCENARIO! --runs !RUNS! --max-turns !MAXTURNS! !MODELARG! --out evals/flow/results/!NAME!.json --keep-to evals/flow/results/!NAME! >nul
if errorlevel 1 (
  echo 測定が途中で止まりました。上の表示を確かめてください。
  goto :end
)

echo.
echo [3/3] 結果
set "PREV="
set "LAST="
for /f "delims=" %%f in ('dir /b /o:n "!RESULTS!\*-!SCENARIO!.json" 2^>nul') do (
  set "PREV=!LAST!"
  set "LAST=%%f"
)
if defined PREV (
  echo 同じ場面の前回の結果と比べます。
  docker run --rm -v "!RESULTS!:/work/evals/flow/results" --entrypoint python3 !IMAGE! evals/flow/compare.py "evals/flow/results/!PREV!" "evals/flow/results/!LAST!"
) else (
  echo 同じ場面の前回の結果がありません。今回の結果を表示します。
  docker run --rm -v "!RESULTS!:/work/evals/flow/results" --entrypoint python3 !IMAGE! evals/flow/compare.py "evals/flow/results/!LAST!"
)
echo.
echo 結果のファイル：evals\flow\results\!NAME!.json
echo やり取りの記録：evals\flow\results\!NAME!\run*\transcript.json

:end
echo.
pause
endlocal
