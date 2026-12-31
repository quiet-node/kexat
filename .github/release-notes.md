This is a trial version of Kexat, for trying it out with made-up passwords only. Do not save a real one. These protections are missing:

- Every program that runs in your macOS account can read all saved values. Kexat asks for no Touch ID and does not tell apps or AI agents apart.
- The key lies in a file beside the vault. Whoever gets both files, from a Mac without FileVault or from a Time Machine backup, can open the vault.
- Kexat does not check whether FileVault is on or automatic login is off.
- There is no recovery key and no backup. If the key file is lost or damaged, everything saved is lost.
- There is no log, and Kexat does not notice when somebody puts an older or a changed vault in place.
- Nothing limits how much a program saves, changes or deletes.
- Another program in your macOS account can replace Kexat itself, during the installation or later. No administrator password stands in front of that.
- Do not rely on a check by macOS: the programs carry no signature of a known developer.
- The review of how Kexat encrypts is not finished, and nobody from outside the project has checked Kexat.
- Version 0.1 and later do not open this vault.

It needs a Mac with an Apple chip and macOS 15 or later.

The line in Terminal that installs or updates Kexat downloads the installer of one release, compares its SHA-256 and only then runs it. The installer compares the SHA-256 of the programs in the same way. That finds a damaged or replaced file. It does not help against somebody who controls the GitHub account of the project: they can publish another release with another line.

After the installation:

    ~/kexat-app/kexat setup
    ~/kexat-app/kexat add my-login --username me
    ~/kexat-app/kexat list
    ~/kexat-app/kexat get my-login
    ~/kexat-app/kexat stop

To remove Kexat, run `~/kexat-app/kexat stop` and delete the folders `kexat-app` and `kexat-demo` in your home folder. That deletes the saved logins too.
