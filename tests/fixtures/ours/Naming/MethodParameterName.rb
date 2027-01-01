#--- {"source": "def a(b, é, _c, _, *d, **e, &f); end\ndef self.a(d2 = 2, *fF, bB:, cC: 1, _e3: 4); end\ndef a(*, **, &); end\ndef a(...); end\ndef a(__b, _B, dDé); end\ndef a(**nil); end\ndef a = b\n"}
#--- {"config": {"AllowNamesEndingInNumbers": false, "MinNameLength": 2, "AllowedNames": ["a1"], "ForbiddenNames": ["foo", "b"]}, "source": "def a(a1, b2, foo, _foo, b, *d4, c3: 1, &_e5)\r\nend\r\n"}
#--- {"config": {"MinNameLength": 1, "ForbiddenNames": [], "AllowedNames": []}, "source": "def a(b, cC, dé, é); end\n"}
