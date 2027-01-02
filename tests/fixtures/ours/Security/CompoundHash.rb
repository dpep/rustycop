#--- {"source": "def hash\n  a ^ b\nend"}
#--- {"source": "def hash\n  a ^ b ^ c\nend"}
#--- {"source": "def hash\n  a + b * c\nend"}
#--- {"source": "def hash\n  a.+(b, c)\nend"}
#--- {"source": "def hash\n  a&.+(b)\nend"}
#--- {"source": "def hash\n  +a\nend"}
#--- {"source": "def hash\n  @a ^= b\nend"}
#--- {"source": "def hash\n  a.b |= c\nend"}
#--- {"source": "def hash\n  a -= b\nend"}
#--- {"source": "def hash\n  a ||= b + c\nend"}
#--- {"source": "def hash\n  a ^= b + c\nend"}
#--- {"source": "def hash(a)\n  a ^ b\nend"}
#--- {"source": "def self.hash\n  a ^ b\nend"}
#--- {"source": "def a.hash = b | c"}
#--- {"source": "define_method(:hash) { a + b }"}
#--- {"source": "define_method(:hash) { |c| a + b }"}
#--- {"source": "define_method(:hash) { || a + b }"}
#--- {"source": "define_method(:hash, 1) { a + b }"}
#--- {"source": "define_method('hash') { a + b }"}
#--- {"source": "a.define_singleton_method(:hash) { b + c }"}
#--- {"source": "a&.define_method(:hash) { b + c }"}
#--- {"source": "define_method(:hash) { _1 + b }"}
#--- {"source": "[a].hash"}
#--- {"source": "[a, b].hash"}
#--- {"source": "[].hash"}
#--- {"source": "[*a].hash"}
#--- {"source": "%w[a].hash"}
#--- {"source": "[a]&.hash"}
#--- {"source": "[a.hash].hash"}
#--- {"source": "[a.hash, b].hash"}
#--- {"source": "[a.hash, b.hash]&.hash"}
#--- {"source": "[a&.hash, hash].hash"}
#--- {"source": "[[a.hash]].hash"}
#--- {"source": "[a.hash(1)].hash"}
#--- {"source": "a[b.hash].hash"}
#--- {"source": "[[a].hash].hash"}
#--- {"source": "[a].hash(1)"}
#--- {"source": "def hash\n  def a\n    b + c\n  end\nend"}
#--- {"source": "def hash\n  a(b + c, d * e)\nend"}
#--- {"source": "def hash = [a].hash ^ b"}
#--- {"source": "a + def hash\n  b + c\nend"}
