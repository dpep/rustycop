#--- {"source": "class A\n  def method_missing; end\n  def self.method_missing; end\n  def self.respond_to_missing?; end\n  class B\n    def respond_to_missing?; end\n  end\nend\ndef method_missing; end\n"}
#--- {"source": "def method_missing; end\n"}
#--- {"source": "def method_missing; end\ndef respond_to_missing?; end\n"}
#--- {"source": "class A\n  a do\n    def method_missing(é) = b\n  end\n  def respond_to_missing?(*) = true\n  class << self\n    def method_missing; end\n  end\nend\n"}
