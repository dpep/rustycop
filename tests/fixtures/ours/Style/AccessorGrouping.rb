#--- {"source": "class A\n  attr_reader :é\n  attr_reader :b, :é\n\n  # a\n  attr_reader :c\n  attr_writer :d; attr_writer 'd'\n  private\n  attr_reader :e\n  private attr_reader :f\n  public\n  attr_reader :g\nend\n"}
#--- {"source": "class << a\n  attr_reader :b\nend\nmodule A\n  attr_reader :b\n  sig { a }\n  attr_reader :c\n\n  sig { a }\n  attr_reader :d\n  a\n  attr_reader :e\n  a\n\n  attr_reader :f\n  b #: a\n  attr_reader :g\n  a { attr_reader :h }\n  attr_reader :i\n  attr_reader\n  self.attr_reader :j\nend\n"}
#--- {"source": "class A\n  attr_reader :b\n  C = 1\n  attr_reader :d\n  E = 1\nend\nclass A\n  attr_reader :b\n  attr_reader :c\n  C = 1\n  attr_reader :d\nend\n"}
#--- {"why": "Above the first line is the last one.", "source": "class A; attr_reader :b; attr_reader :c; end\n# a"}
#--- {"source": "class A; attr_reader :b; attr_reader :c; end\n"}
#--- {"config": {"EnforcedStyle": "separated"}, "source": "class A\n  attr_reader :b, :é # a\n  attr_reader :c,\n              # b\n              :d, # d\n              :e # e\n  attr_reader(:f, :f)\n  attr_reader :g\nend\nclass A\n  attr_accessor :b, *c\nend\nmodule A\n  def self.a = (attr :b, :c)\nend\nclass A\n  begin\n    attr :b, :c\n  end\nend\nclass A\n  def b; attr :b, :c; end\nend\n"}
#--- {"source": "class << attr_reader :a\n  attr_reader :b\nend\n"}
#--- {"source": "class A < attr_reader(:a)\n  attr_reader :b\nend\n"}
#--- {"source": "class << attr_reader :a\n  attr_reader :b\n  attr_reader :c\nend\n"}
