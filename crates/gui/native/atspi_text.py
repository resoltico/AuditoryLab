"""Read the current AT-SPI document without reusing offsets from an earlier read."""


def text_of(node):
    # The provider resolves -1 to the end of the document in this request.
    return node.queryText().getText(0, -1)
