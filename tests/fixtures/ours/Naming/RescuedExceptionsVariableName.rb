#--- {"source": "begin\n  a\nrescue B => c\n  p(c, c: c)\n  d { c }\nend\np c\nc = 1\np c\n"}
#--- {"source": "begin\n  a\nrescue B => c\n  p c\n  c = f(c)\n  p c\nend\np c\n"}
#--- {"source": "begin\n  a\nrescue B => c\n  c, d = c\n  p c\nend\n"}
#--- {"source": "begin\n  a\nrescue B => _c\n  p _c\nend\nbegin\n  a\nrescue B => _e\nend\nbegin\n  a\nrescue B => @é\n  p @é\nend\nbegin\n  a\nrescue B => c.d\nend\nbegin\n  a\nrescue B => c[0]\nend\nbegin\n  a\nrescue B => C::D\nend\n"}
#--- {"source": "begin\n  a\nrescue B => c\n  begin\n    f\n  rescue D => g\n    p g\n  end\n  p c\nend\n"}
#--- {"source": "begin\n  a\nrescue B => c\n  e = 1\n  p e\n  p c\nend\n"}
#--- {"source": "begin\n  a\nrescue B => c\n  p c\nend.foo\ndef x\n  a\nrescue => c\n  p \"#{c}\"\nelse\n  p c\nend\nx do\n  a\nrescue => c\n  c += 1\n  p c\nend\n"}
#--- {"source": "begin\n  a\nrescue B => c\n  p(c:)\nrescue D => f\n  c ||= 1\n  p f\nend\np c\n"}
#--- {"source": "begin\n  a\nrescue B => e\n  p e\nrescue => _e\nend\n", "config": {"PreferredName": "err"}}
