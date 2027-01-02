#--- {"source": "Integer(a) rescue nil\nKernel&.Float(a) rescue nil\n::Kernel::Integer(a, 10) rescue nil\nFloat(a, 1) rescue nil\nA.Integer(a) rescue nil\nInteger(a) rescue 0\n"}
#--- {"source": "begin\n  Integer(a)\nrescue\nend\nbegin\n  Integer(a)\nrescue ArgumentError, ::TypeError\n  nil\nend\nbegin\n  Integer(a)\nrescue *A\nend\nbegin\n  Integer(a)\nrescue A\n  nil\nend\n"}
#--- {"source": "def a\n  Integer(b)\nrescue\n  nil\nend\ndef a\n  Integer(b)\nrescue\nend\nbegin\n  Integer(b)\nrescue => e\n  nil\nend\nbegin\n  Integer(b)\nrescue\n  nil\nelse\n  c\nend\nbegin\n  Integer(b)\nrescue\n  nil\nensure\n  c\nend\n"}
#--- {"source": "Integer(a, exception: true) rescue nil\nInteger(a, b: 1) rescue nil\nInteger(a, **b) rescue nil\nInteger a rescue nil\nInteger() rescue nil\nInteger(a) { } rescue nil\nInteger(a, &b) rescue nil\n"}
#--- {"source": "Integer(a) rescue nil\n", "ruby": "2.5"}
#--- {"source": "begin\n  a\n  Integer(b) rescue nil\nend\n"}
