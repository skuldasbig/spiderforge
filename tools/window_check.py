"""4.5: Prüft das echte Fenster (crates/spider-app/examples/photo.rs), unter Windows auf einem Desktop, den niemand sieht.

    python tools/window_check.py PROGRAMM
"""
import ctypes as C
import os
import subprocess
import sys


def main():
    program = os.path.abspath(sys.argv[1])
    if os.name != "nt":
        return subprocess.run([program], timeout=60).returncode
    import ctypes.wintypes as W
    user32 = C.WinDLL("user32", use_last_error=True)
    user32.CreateDesktopW.restype = W.HANDLE
    user32.CreateDesktopW.argtypes = [W.LPCWSTR, W.LPCWSTR, C.c_void_p, W.DWORD, W.DWORD, C.c_void_p]
    name = "spider_check_%d" % os.getpid()
    if not user32.CreateDesktopW(name, None, None, 0, 0x10000000, None):        # GENERIC_ALL
        raise C.WinError(C.get_last_error())

    # subprocess kann keinen Desktop angeben, deshalb CreateProcess selbst
    class STARTUPINFOW(C.Structure):
        _fields_ = [("cb", W.DWORD), ("a", W.LPWSTR), ("lpDesktop", W.LPWSTR), ("b", W.LPWSTR), ("numbers", W.DWORD * 7),
                    ("dwFlags", W.DWORD), ("c", W.WORD), ("d", W.WORD), ("e", C.c_void_p),
                    ("handles", W.HANDLE * 3)]

    class PROCESS_INFORMATION(C.Structure):
        _fields_ = [("hProcess", W.HANDLE), ("hThread", W.HANDLE), ("pid", W.DWORD), ("tid", W.DWORD)]
    kernel32 = C.WinDLL("kernel32", use_last_error=True)
    kernel32.GetStdHandle.restype = W.HANDLE
    kernel32.GetStdHandle.argtypes = [W.DWORD]
    kernel32.SetHandleInformation.argtypes = [W.HANDLE, W.DWORD, W.DWORD]
    kernel32.WaitForSingleObject.argtypes = [W.HANDLE, W.DWORD]
    kernel32.TerminateProcess.argtypes = [W.HANDLE, W.UINT]
    kernel32.GetExitCodeProcess.argtypes = [W.HANDLE, C.POINTER(W.DWORD)]
    startup = STARTUPINFOW(cb=C.sizeof(STARTUPINFOW), lpDesktop="winsta0\\" + name, dwFlags=0x100)
    for i, number in enumerate((-10, -11, -12)):
        startup.handles[i] = kernel32.GetStdHandle(number & 0xFFFFFFFF)
        kernel32.SetHandleInformation(startup.handles[i], 1, 1)
    process = PROCESS_INFORMATION()
    command = C.create_unicode_buffer(subprocess.list2cmdline([program]))
    if not kernel32.CreateProcessW(None, command, None, None, True, 0, None, None, C.byref(startup), C.byref(process)):
        raise C.WinError(C.get_last_error())
    if kernel32.WaitForSingleObject(process.hProcess, 60000):
        kernel32.TerminateProcess(process.hProcess, 1)                          # nur das eben gestartete
        print("FAIL  das Fenster ist nach einer Minute noch offen")
        return 1
    code = W.DWORD()
    kernel32.GetExitCodeProcess(process.hProcess, C.byref(code))
    return code.value


if __name__ == "__main__":
    sys.exit(main())
