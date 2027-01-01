#!/usr/bin/env python3
"""What counts as the same code of a cop. Needs Ruby 3.4. Run as script/versions_test.py."""

import collections
import json
import pathlib
import subprocess
import tempfile
import unittest

import versions

COP = """
module RuboCop
  module Cop
    module Layout
      class {name} < {parent}
        include Nearby

        def on_send(node)
          add_offense(node) if {asks}?(node)
        end
      end
    end
  end
end
"""
NEARBY = """
module RuboCop
  module Cop
    # Looks around.
    module Nearby
      def aligned?(node)
        lines_around(node).any?
      end

      def spaced?(node)
        node.source.start_with?(" ")
      end

      private

      def lines_around(node)
        [node.line - 1, node.line + 1]
      end
    end
  end
end
"""
TREE = {
    "cop/base.rb": "module RuboCop\n  module Cop\n    class Base; end\n  end\nend\n",
    "cop/mixin/nearby.rb": NEARBY,
    "cop/layout/aligned.rb": COP.format(name="Aligned", parent="Base", asks="aligned"),
    "cop/layout/spaced.rb": COP.format(name="Spaced", parent="Base", asks="spaced"),
    "cop/layout/inherits.rb": COP.format(name="Inherits", parent="Aligned", asks="spaced"),
}


class SameCode(unittest.TestCase):
    def dropped(self, file, old, new):
        """The cops that are no longer claimed when the release changed `file`."""
        self.assertIn(old, TREE[file])
        changed = {**TREE, file: TREE[file].replace(old, new)}
        differing = collections.defaultdict(dict)
        versions.compare_code(code(TREE), code(changed), differing)
        return set(differing)

    def test_a_changed_mixin_drops_the_cops_that_call_it(self):
        gone = self.dropped("cop/mixin/nearby.rb", "node.line + 1", "node.line + 2")
        self.assertEqual(gone, {"Layout/Aligned", "Layout/Inherits"})

    def test_a_changed_superclass_drops_its_cops(self):
        gone = self.dropped("cop/layout/aligned.rb", "if aligned?", "unless aligned?")
        self.assertEqual(gone, {"Layout/Aligned", "Layout/Inherits"})

    def test_a_method_that_nobody_calls_drops_nothing(self):
        gone = self.dropped("cop/mixin/nearby.rb", "      private\n", "      def far?(node) = node.nil?\n\n      private\n")
        self.assertEqual(gone, set())

    def test_a_method_in_front_of_another_drops_the_cops_that_call_it(self):
        gone = self.dropped("cop/mixin/nearby.rb", "      private\n", "      def add_offense(node) = nil\n\n      private\n")
        self.assertEqual(gone, {"Layout/Aligned", "Layout/Inherits", "Layout/Spaced"})

    def test_a_method_called_by_a_computed_name_counts(self):
        sends = "send(:\"#{node.type}?\", node)"
        gone = self.dropped("cop/mixin/nearby.rb", 'node.source.start_with?(" ")', sends)
        self.assertEqual(gone, {"Layout/Spaced", "Layout/Inherits"})
        before = code({**TREE, "cop/mixin/nearby.rb": NEARBY.replace('node.source.start_with?(" ")', sends)})
        self.assertIn("cop/mixin/nearby.rb RuboCop::Cop::Nearby lines_around", before["cops"]["Layout/Spaced"])

    def test_comments_and_layout_are_no_code(self):
        self.assertEqual(self.dropped("cop/mixin/nearby.rb", "# Looks around.\n", "# Looks here\n\n    # and there.\n"), set())


def code(tree):
    with tempfile.TemporaryDirectory() as root:
        for path, text in tree.items():
            file = pathlib.Path(root, "lib/rubocop", path)
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_text(text)
        command = ["ruby", str(versions.RECORD / "code.rb")]
        return json.loads(subprocess.run(command, cwd=root, check=True, stdout=subprocess.PIPE).stdout)


if __name__ == "__main__":
    unittest.main()
