#--- {"source": "def a(\n      b,\n  c)\nend\ndef a(\n  b\n)\nend\n  def self.a(\nb = 1)\n  end\ndef a(b,\n  c)\nend\nx = def a(\n    b)\nend\nprivate def a(\n  b)\nend\ndef a(\n  *)\nend\n"}
#--- {"source": "def a(\n      b)\nend\n  def c(\n      b)\n  end\n", "config": {"EnforcedStyle": "align_parentheses"}}
#--- {"source": "def a(\n  b)\nend\n", "config": {"IndentationWidth": 4}}
