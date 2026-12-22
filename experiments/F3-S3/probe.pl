#!/usr/bin/perl
# F3/S3: one direct file system call per invocation, so the kernel's own answer is recorded.
# Exit 0: the call succeeded. Exit 1: it failed, with the system error text on standard error.
# File content is never printed.
use strict;
use warnings;
use Fcntl qw(O_RDONLY O_WRONLY O_APPEND O_CREAT O_EXCL);

# System call numbers from sys/syscall.h of the macOS SDK.
use constant { SYS_statfs64 => 345, SYS_fsgetpath => 427, SYS_clonefileat => 462, AT_FDCWD => -2 };

my ($op, @arg) = @ARGV;

sub fail { printf STDERR "%s: %s (errno %d)\n", $op, "$!", $! + 0; exit 1 }

my %ops = (
    list => sub {
        opendir(my $dir, $arg[0]) or fail();
        my @names = grep { $_ ne '.' && $_ ne '..' } readdir $dir;
        print "opened, ", scalar(@names), " entries: @names\n";
    },
    stat => sub { my @s = lstat $arg[0] or fail(); print "found, $s[7] bytes\n" },
    # Opens a file or a folder and says nothing about what is inside.
    open => sub {
        if (-d $arg[0]) { opendir(my $dir, $arg[0]) or fail() }
        else            { sysopen(my $file, $arg[0], O_RDONLY) or fail() }
        print "opened\n";
    },
    read => sub {
        sysopen(my $file, $arg[0], O_RDONLY) or fail();
        my $got = sysread($file, my $bytes, 4096);
        defined $got or fail();
        print "read $got bytes, throwaway marker ", ($bytes =~ /kxspikef3s3canary/ ? "seen" : "not seen"), "\n";
    },
    append => sub { sysopen(my $file, $arg[0], O_WRONLY | O_APPEND) or fail(); print "opened for writing\n" },
    create => sub {
        sysopen(my $file, $arg[0], O_WRONLY | O_CREAT | O_EXCL, 0600) or fail();
        unlink $arg[0];
        print "created, then removed\n";
    },
    rename => sub { rename($arg[0], $arg[1]) or fail(); print "renamed\n" },
    unlink => sub { unlink($arg[0]) == 1 or fail(); print "deleted\n" },
    rmdir  => sub { rmdir($arg[0]) or fail(); print "folder deleted\n" },
    link   => sub { link($arg[0], $arg[1]) or fail(); print "hard link made\n" },
    clone  => sub {
        syscall(SYS_clonefileat, AT_FDCWD, $arg[0], AT_FDCWD, $arg[1], 0) == 0 or fail();
        print "cloned\n";
    },
    # Asks for the path of a file number: arg 0 is any path on the volume, arg 1 the file number.
    idpath => sub {
        my $fs = "\0" x 4096;
        syscall(SYS_statfs64, $arg[0], $fs) == 0 or fail();
        my $fsid = substr($fs, 48, 8);
        my $path = "\0" x 4096;
        syscall(SYS_fsgetpath, $path, 4096, $fsid, $arg[1] + 0) > 0 or fail();
        print "path returned: ", unpack('Z*', $path), "\n";
    },
);

defined $op && $ops{$op} or do { print STDERR "unknown operation\n"; exit 2 };
$ops{$op}->();
exit 0;
