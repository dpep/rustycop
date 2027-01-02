#--- {"source": "def a = 1 if b\ndef a() = 1 unless b\ndef a = 1 while b\ndef a = 1 until b\ndef a = 1 and b\ndef a = 1 or b\ndef self.a(b) = 1 if b\n"}
#--- {"source": "  def a = 1 if b\n"}
#--- {"source": "b and def a = 1\nif b then def a = 1 end\nb ? (def a = 1) : 2\n(def a = 1) if b\n"}
#--- {"source": "def a = <<~A if b\n  a\nA\ndef b = a(<<~A) if b\n  a\nA\n"}
#--- {"source": "def a\nend if b\nprivate def a = 1 if b\n"}
#--- {"source": "def a = 1 if b and c\ndef a = 1 and def b = 2\n"}
#--- {"source": "if def a = 1 then def b = 2 end\n"}
#--- {"source": "def a = 1 if b\n", "others": {"Layout/IndentationWidth": {"Width": 4}}}
