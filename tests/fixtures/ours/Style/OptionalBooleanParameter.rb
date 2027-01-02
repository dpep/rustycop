#--- {"source": "def a(b = !true, c = (true), d = nil); end\ndef a(é = true); end\ndef respond_to_missing?(a, b = false); end\ndef self.a(b  =  false) = c\n"}
#--- {"source": "def a(b = true); end\ndef b(c = true); end\n", "config": {"AllowedMethods": ["a"]}}
#--- {"source": "def a(b = true); end\n", "config": {"AllowedMethods": null}}
