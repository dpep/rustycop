#--- {"source": "A ||= 1"}
#--- {"source": "A::B ||= 1"}
#--- {"source": "::A ||= 1"}
#--- {"source": "self::A ||= 1"}
#--- {"source": "A &&= 1"}
#--- {"source": "A += 1"}
#--- {"source": "a ||= 1"}
#--- {"source": "def a\n  self::B ||= 1\nend"}
#--- {"source": "def a.b = self::B ||= 1"}
#--- {"source": "A ||=\n  1"}
#--- {"source": "-> { A ||= 1 }"}
#--- {"source": "A::b ||= 1"}
#--- {"source": "A[1] ||= 1"}
#--- {"source": "A ||= B ||= 1"}
