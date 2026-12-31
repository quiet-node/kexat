"""Tests of check_built_code.py on small assembly files written by hand."""
import os, sys, unittest
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import check_built_code as c

RUN = "__RINvNtCs1_12kexat_crypto5stack3runNCNv4seal0E"
PANIC = "__RNvNtCs2_4core9panicking5panic"

def assembly(**bodies):
    out = ["\t.section\t__TEXT,__text,regular,pure_instructions"]
    for name, body in bodies.items():
        name = {"run": RUN}.get(name, name)
        out += [f"\t.globl\t{name}", f"{name}:", "\t.cfi_startproc", "Lloh0:"] + [f"\t{line}" for line in body] + ["Lfunc_end0:", "\t.cfi_endproc"]
    return out

def refused(*files, wiped=16384):
    return c.check(files, wiped)[1]

class Depth(unittest.TestCase):
    def test_depth_is_the_deepest_path_also_through_another_file(self):
        one = assembly(run=["sub\tsp, sp, #64", "stp\tx29, x30, [sp, #48]            ; 16-byte Folded Spill", "bl\t_a", "bl\t_b", "ret"],
                       _a=["stp\tx29, x30, [sp, #-16]!", "ret"])
        two = assembly(_b=["sub\tsp, sp, #1, lsl #12 ; =4096", "sub\tsp, sp, #32", "ret"])
        report, why = c.check([one, two], 16384)
        self.assertEqual(why, [])
        self.assertTrue(report[0].startswith(f"{64 + 4096 + 32} of 16384 bytes"), report[0])

    def test_as_deep_as_the_wipe_is_refused(self):
        program = assembly(run=["sub\tsp, sp, #64", "ret"])
        self.assertTrue(refused(program, wiped=64))
        self.assertFalse(refused(program, wiped=65))

    def test_system_call_and_panic_and_local_jump(self):
        program = assembly(run=["bl\t_memcpy", "b\tLBB0_1", f"bl\t{PANIC}"])
        report, why = c.check([program], 2000)
        self.assertEqual(why, [])
        self.assertTrue(report[0].startswith("1024 of"))

    def test_what_cannot_be_followed_is_refused(self):
        for line in ("blr\tx8", "br\tx8", "bl\t_unknown", "sub\tsp, sp, x9", "and\tsp, x9, #0xffffffffffffffe0", "cmp\tsp, x9", f"bl\t{RUN}", "bl\t_verify_fail", ".inst\t0xd503201f"):
            with self.subTest(line):
                self.assertTrue(refused(assembly(run=[line])))

    def test_no_root_is_refused(self):
        self.assertTrue(refused(assembly(_a=["ret"])))

    def test_two_functions_with_one_name_are_refused_only_if_they_differ(self):
        run = assembly(run=["bl\t_a"])
        self.assertFalse(refused(run, assembly(_a=["ret"]), assembly(_a=["ret"])))
        self.assertTrue(refused(run, assembly(_a=["ret"]), assembly(_a=["nop", "ret"])))

class Reading(unittest.TestCase):
    def test_division_is_refused_also_in_a_called_function(self):
        for line in ("udiv\tw0, w1, w2", "sdiv\tx0, x1, x2", "bl\t___udivti3", "bl\t___umodti3"):
            with self.subTest(line):
                why = refused(assembly(run=["bl\t_a"], _a=[line], ___udivti3=["ret"], ___umodti3=["ret"]))
                self.assertTrue(any("a division" in reason for reason in why), why)

    def test_branch_and_address_are_marked_for_the_reader(self):
        report, _ = c.check([assembly(run=["b.ne\tLBB0_1", "ldrb\tw0, [x1, x2]", "ldr\tx0, [x1, #8]"])], 16384)
        self.assertEqual(sum(line.startswith("READ") for line in report), 2)

if __name__ == "__main__":
    unittest.main()
