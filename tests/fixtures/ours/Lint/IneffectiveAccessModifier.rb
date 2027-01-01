#--- {"source": "class A\n  private\n  def self.a; end\n  protected\n  def self.é; end\n  public\n  def self.c; end\n  module_function\n  def self.d; end\nend\n"}
#--- {"source": "module A\n  private\n  def self.a; end\n  def self.b; end\n  def self.c; end\n  def self.d; end\n  private_class_method :a, 'b', [:c]\n  x { private_class_method :d }\nend\n"}
#--- {"source": "class A\n  private\n  begin\n    def self.a; end\n    public\n    def self.b; end\n  end\n  def self.c; end\n  foo { def self.d; end }\nend\n"}
#--- {"source": "class A\n  private :a\n  def self.b; end\n  private\n  self.private_class_method :c\n  def self.c; end\nend\nclass B\n  def self.b; end\nend\nclass << self\n  private\n  def self.b; end\nend\nclass C\n  private()\n  def x.y; end\nend\n"}
