#--- {"source": "class A\n  attr_reader :a\n  def b; end\n  attr_reader :a\n  attr_writer :b\n  attr :é # c\n  b\n  attr_reader :a\n\n  b\n  attr_reader :a\n  alias b c\n  attr_accessor :a\n  alias_method :a, :b\n  attr_accessor :a\n  private\n  attr_accessor :a\n  x.private\n  attr_accessor(\n    :a\n  )\n  b\n  attr_reader :a; b\n  attr_reader :a; b\n  c\n  x.attr_reader :a\n  b\n  attr_reader\n  b\n  attr_reader :a\n  # a\n  b\n  attr_reader :a\n  # a\n\n  b\n  attr_reader :a\n  x.attr :b\n  attr_reader :a\nend\n"}
#--- {"source": "class A\n  attr_reader :a\n  # rubocop:enable A\n  b\n  attr_reader :a\n  # rubocop:enable A\n\n  b\n  attr_reader :a\n  # rubocop:disable A\n  b\n  attr_reader :a # rubocop:enable A\n  b\n  attr_reader :a\n  b # rubocop:enable A\nend\n"}
#--- {"source": "attr_reader :a\n"}
#--- {"source": "attr_reader :a\n\n"}
#--- {"source": "if a\n  attr_reader :a\n  b\nend\nif a\n  attr_reader :a\nelse\n  b\nend\nbegin\n  attr_reader :a\nrescue\n  b\nend\na do\n  attr_reader :a\nend\nattr_reader(:a).b(\n  c)\nattr_reader(:a) &&\n  b\nprivate attr_reader(:a),\n  b\nattr_reader <<~A\n  a\nA\nb\n"}
#--- {"source": "class A\r\n  attr_reader :a\r\n  b\r\nend\r\n"}
#--- {"source": "class A\n  attr_reader :a\n  b\nend\n__END__\n"}
#--- {"source": "class A\n  attr_reader :a\n  alias b c\n  attr_reader :a\n  private\n  attr_reader :a\n  é :b\n  attr_reader :a\n  attr :b\nend\n", "config": {"AllowAliasSyntax": false, "AllowedMethods": ["é"]}}
