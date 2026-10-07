@echo off
powershell -NoProfile -ExecutionPolicy Bypass -File windows.ps1 -Run "%CD%" -KitOwnsLocks
