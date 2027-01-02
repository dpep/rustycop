#---
A.find_by_a(1)
A.find_by_a!(1)
A&.find_by_a 1
A.find_by_a_and_b(1, 2)
A.find_by_a_and_b!(a, b) { c }
A.find_by_a_and_b(1)
A.find_by_a(1, 2)
A.find_by_a
A.find_by_(1)
A.find_by_!(1)
A.find_by_!
A.find_by__and_(1)
A.find_by__and_a(1, 2)
A.find_by_and_(1)
A.find_by_a_and_(1)
A.find_by_a_and__and_(1)
A.find_by__and_
A.find_by_a_and_and_b(1, 2)
A.find_by_a?(1)
A.find_by_a = 1
A.find_by_a!(b, &c)
A.find_by_a(&c)
A.find_by_a(b: 1)
A.find_by_a({ b: 1 })
A.find_by_a(*b)
A.find_by_a([1, 2])
A.find_by_a(B.find_by_b(1))
A.find_by_sql(1)
A.find_by_token_for(1, 2)
Gem::Specification.find_by_name(1)
::Gem::Specification.find_by_name(1)
A.find_by_é(1)
find_by_a(1)
self.find_by_a(1)
A.find_by_a(<<~B)
  1
B
#---
class A < ApplicationRecord
  find_by_a(1)
  def a = find_by_a!(1)
  class B
    find_by_a(1)
  end
  class << self
    find_by_a(1)
  end
  find_by_sql(1)
end
class A < ::ActiveRecord::Base; find_by_a(1); end
class A < ::ApplicationRecord; find_by_a(1); end
class A < B::ApplicationRecord; find_by_a(1); end
class A < ActiveRecord; find_by_a(1); end
class A < a(find_by_a(1)); end
class A < ApplicationRecord::B; find_by_a(1); end
Class.new(ApplicationRecord) { find_by_a(1) }
module A; find_by_a(1); end
#--- {"config": {"AllowedMethods": ["find_by_a"], "Whitelist": ["find_by_b"], "AllowedReceivers": ["A", "a.b"]}}
B.find_by_a(1)
B.find_by_b(1)
B.find_by_sql(1)
A.find_by_c(1)
::A.find_by_c(1)
a.b.find_by_c(1)
a . b.find_by_c(1)
