"""Keep address calculations and multi-byte boundaries reliable in ROM listings."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'tools'))
from gb_disasm import instruction


class DisassemblyChecks(unittest.TestCase):
    def test_relative_branch_uses_cpu_address(self):
        data = bytes(0x4000) + bytes.fromhex('20fc')
        self.assertEqual(instruction(data, 0x4000), (0x4002, 'jr nz,$3FFE'))

    def test_absolute_operand_and_cb_instruction(self):
        data = bytes.fromhex('ea83dbcb3c')
        self.assertEqual(instruction(data, 0), (3, 'ld [$DB83],a'))
        self.assertEqual(instruction(data, 3), (5, 'srl h'))

    def test_truncated_word_is_rejected(self):
        with self.assertRaises(ValueError):
            instruction(bytes.fromhex('cd83'), 0)

    def test_invalid_opcode_stays_a_data_byte(self):
        end, text = instruction(bytes.fromhex('ed'), 0)
        self.assertEqual(end, 1)
        self.assertIn('invalid SM83 opcode', text)
