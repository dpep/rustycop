#--- {"source": "class A\n  # a\n  private def b; end # c\n\n  def d; end\n  private :d\nend\n", "config": {"EnforcedStyle": "group"}}
#--- {"source": "class A\n  private\n\n  def a; end\n\n  private def b; end\n  private def c; end\nend\n", "config": {"EnforcedStyle": "group"}}
#--- {"source": "class A; private def a; end; end\nprivate def b; end\n", "config": {"EnforcedStyle": "group"}}
#--- {"source": "class A\n  private(*a)\n  private(*%i[a b])\n  private(*A)\n  private(*[:a])\n  private foo\n  x(private)\n  private :a if b\nend\n", "config": {"EnforcedStyle": "group"}}
#--- {"source": "class A\n  private attr_reader :a\n  private alias_method :a, :b\n  private attr\nend\n", "config": {"EnforcedStyle": "group"}}
#--- {"source": "class A\n  def b; end\n  def c; end\n  private :b, :c\n  private :b, :d\n  private attr_reader :a\n  private alias_method :a, :b\nend\n", "config": {"EnforcedStyle": "group", "AllowModifiersOnSymbols": false, "AllowModifiersOnAttrs": false, "AllowModifiersOnAliasMethod": false}}
#--- {"source": "class A\n  private\n\n  # a\n  def b; end\n\n  x\n  def c; end\n  public\n  def d; end\nend\n", "config": {"EnforcedStyle": "inline"}}
#--- {"source": "class A\n  private # x\n  def b = c\n  def d = e f\nend\nclass B\n  private\n  def b = c { }\n  def d = (e f)\nend\n", "config": {"EnforcedStyle": "inline"}}
#--- {"source": "class A\n  private\n  def a = b do\n  end\nend\nclass B\n  private\n  def a = -> do end\nend\nclass C\n  private\n  def a = (not b)\nend\n", "config": {"EnforcedStyle": "inline"}}
#--- {"source": "class A\n  private; def a; end\nend\nbegin\n  private\n  def b; end\nend\nprivate\n", "config": {"EnforcedStyle": "inline"}}
