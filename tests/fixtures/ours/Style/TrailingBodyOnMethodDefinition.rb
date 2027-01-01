#--- {"source": "def a; b\nend\ndef a(b = (1;2)); c\nend\n  private def a; b; c # é\n  end\ndef self.a() b\nend\ndef a; (b; c)\nend\ndef a; b rescue c\nend\ndef a; b\nrescue\nend\n"}
#--- {"source": "def a = b(\n  c)\ndef é(c); [\n  1] end\ndef a; <<~A\n  b\n  A\nend\n"}
#--- {"source": "def a\n  b; end\ndef a; end\ndef a; b; end\n"}
#--- {"source": "def a; b\nend\n", "config": {"IndentationWidth": 4}}
