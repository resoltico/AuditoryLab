import unittest

from atspi_text import text_of


class ClearingText:
    def __init__(self):
        self.value = "first native line\nsecond native line"
        self.reads = []

    def queryText(self):
        return self

    @property
    def characterCount(self):
        old_count = len(self.value)
        self.value = ""
        return old_count

    def getText(self, start, end):
        self.reads.append((start, end))
        if end == -1:
            end = len(self.value)
        if end > len(self.value):
            raise IndexError("Index is too big.")
        return self.value[start:end]


class WholeText(unittest.TestCase):
    def test_numeric_endpoint_can_go_stale_after_clear(self):
        node = ClearingText()
        with self.assertRaisesRegex(IndexError, "Index is too big"):
            node.getText(0, node.characterCount)
        self.assertEqual(text_of(node), "")

    def test_one_request_returns_the_complete_literal_document(self):
        node = ClearingText()
        self.assertEqual(text_of(node), "first native line\nsecond native line")
        self.assertEqual(node.reads, [(0, -1)])
