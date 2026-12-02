@echo off
cd /d "C:\Users\Marius\Documents\Default Project\FileConverterRust"
set RUST_BACKTRACE=1
target\release\fileconverterrust-slint.exe 2> error.log
