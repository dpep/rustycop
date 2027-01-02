#--- {"ruby":"3.4"}
def é?; end
def self.é?; end
a.é?
aéèbè!
aéèb = :é
:É
%i[é]
@é
def é=(v); end
x = { é: é, É: 1 }
É::È
a if é?
alias é? è!
undef è!
#--- {"ruby":"3.4","config":{"AsciiConstants":false}}
É::è
É()
#--- {"why":"The parser gem has other tokens."}
def é?; end
def self.é?; end
def É.ö!; end
def É.é; end
def é.è?; end
alias é? è!
alias é è!
undef è!
undef a, é?, É
a.é?
aé?
É
É.a
É = 1
Aé = 1
Aé::É
É()
é?
:é?
def a.é; end; é!
undef :é?
x = { É: 1, é: 2, é?: 3 }
def self.é=(v); end
return é?
#--- {"config":{"AsciiConstants":false}}
É::Aé
#--- {"source": "alias:é è!\nalias :a é?\nundef :é, è!\n", "ruby": "2.7"}
#--- {"source": "alias :\"a b\" è!\nalias + è!\nalias if è!\nalias []= è!\nalias a b; è!\n%w[alias a]; è!\nalias A :a; è?\n alias a b\nè!\n", "ruby": "2.7"}
