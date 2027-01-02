#--- {"source": "def a(b = b); end\ndef a(b: b) end\ndef a(b = c = b) end\ndef a(b = c = d = c) end\ndef a(b = (b)) end\ndef a(b = b.c) end\ndef a(b = @b) end\ndef a(b = @c = b) end\ndef a(b = c = 1) end\na { |é = é| }\n->(b: c = b) { }\ndef a(c, b = c) end\ndef a(b = b()) end\n", "ruby": "3.4"}
#--- {"source": "def a(b: b) end\ndef a(b = c = b) end\n", "ruby": "3.4"}
