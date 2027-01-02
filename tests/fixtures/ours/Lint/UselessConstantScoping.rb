#--- {"source": "class A\n  private\n  B = 1\n  private_constant :C, 'D'\n  C = 2\nend\n"}
#--- {"source": "class A\n  private\n  B = 1\n  C = 2\n  private_constant :C, 'B'\nend\n"}
#--- {"source": "class A\n  private\n  public\n  B = 1\n  private\n  C = 2\n  private :d\n  D = 3\n  protected\n  E = 4\nend\n"}
#--- {"source": "private\nA = 1\nb.private_constant :A\nprivate_constant(*c, A)\n"}
#--- {"source": "class A\n  private\n  B = Class.new\n  C = Struct.new(:a) { }\n  D = Class.new.a\n  E ||= 1\n  F, G = 1\n  self::H = 1\n  I = Data.define\nend\n"}
#--- {"source": "a do\n  private\n  B = 1\nend\nbegin\n  private\n  B = 1\nend\n-> do\n  private\n  self::B = 1\nend\n"}
#--- {"source": "class A\n  private\n  B = 1\n  private_constant %i[B]\n  private_constant \"#{a}\" if false\nend\n"}
