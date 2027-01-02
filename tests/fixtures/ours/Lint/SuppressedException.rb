#--- {"source": "begin\nrescue\nend\nbegin\n  a\nrescue A\n  # b\nend\ndef a\n  b\nrescue then nil\nend\na rescue nil\na rescue ()\nbegin; a; rescue; nil; end\n"}
#--- {"source": "begin\n  a\nrescue A\nrescue B # c\n  # d\n  e\nend\na do\n  b\nrescue\nend # c\ndef a = (b rescue nil)\nb rescue nil # c\nx = -> do\n  a\nrescue\nensure\n  # b\n  c\nend\n"}
#--- {"source": "begin\n  a\nrescue\n  # b\nend\nbegin\nrescue\n  nil\nend\na rescue nil\n", "config": {"AllowComments": false, "AllowNil": false}}
