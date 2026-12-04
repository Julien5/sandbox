#![allow(dead_code)]

// https://leetcode.com/problems/add-two-numbers/

struct Node {
    val: u32,
    next: Option<Box<Node>>,
}

impl Node {
    pub fn make(val: u32) -> Node {
        Node { val, next: None }
    }

    pub fn print(&self) {
        println!("val={}", self.val);
    }

    pub fn tail(&self) -> &Node {
        let mut current = self;
        loop {
            if current.next.is_none() {
                return current;
            }
            current = self.next.as_ref().unwrap();
        }
    }
}

fn make_list(vec: &Vec<u32>) -> Node {
    assert!(!vec.is_empty());
    let mut head = Node::make(vec[0]);
    let mut current = &mut head;
    for i in 1..vec.len() {
        let next = Box::new(Node::make(vec[i]));
        current.next = Some(next);
        current = current.next.as_mut().unwrap();
    }
    head
}

fn sum_lists(a: &Node, b: &Node) {
    let mut tail: Option<Box<Node>> = None;
    let mut nodea: Option<&Node> = Some(&a);
    let mut nodeb: Option<&Node> = Some(&b);
    loop {
        let mut val = None;
        if let Some(ca) = nodea {
            val = Some(val.unwrap_or(0) + ca.val);
            nodea = None;
            if let Some(na) = &ca.next {
                nodea = Some(na);
            }
        }
        if let Some(cb) = nodeb {
            val = Some(val.unwrap_or(0) + cb.val);
            nodeb = None;
            if let Some(nb) = &cb.next {
                nodeb = Some(nb);
            }
        }
        if val.is_none() {
            break;
        }
        let new = Some(Box::new(Node::make(val.unwrap())));
        if tail.is_none() {
            tail = new;
        } else {
            tail.as_mut().unwrap().next = new;
        }
    }
}

fn print_list(head: &Node) {
    let mut current = head;
    loop {
        current.print();
        if current.next.is_none() {
            break;
        } else {
            current = current.next.as_ref().unwrap();
        }
    }
}

fn main() {
    println!("Hello, world!");
    let node1 = make_list(&vec![2, 4, 3]);
    let node2 = make_list(&vec![5, 6, 4]);
    print_list(&node1);
    print_list(&node2);
}
