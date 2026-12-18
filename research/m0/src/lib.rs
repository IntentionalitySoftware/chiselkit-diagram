use serde_json::{json, Value};
#[cfg(feature="du")]
use dugong::{*,graphlib::{Graph,GraphOptions}};
#[cfg(feature="md")]
use dagre_rust::*;

#[cfg(feature="parse")]
fn solve(input:&Value)->Value{
    match merman_core::SemanticParser::new().parse_diagram_sync(input.as_str().unwrap()){
        Ok(d)=>match d.model{
            merman_model::SemanticDiagramModel::Flowchart(m)=>json!(m),
            _=>json!({"error":"not flowchart"})
        },
        Err(e)=>json!({"error":e.to_string()})
    }
}
#[cfg(not(feature="parse"))]
fn solve(input:&Value)->Value{
    let opts=GraphOptions{multigraph:true,compound:true,directed:true};
    #[cfg(feature="du")]
    let mut g:Graph<NodeLabel,EdgeLabel,GraphLabel>=Graph::new(opts);
    #[cfg(feature="md")]
    let mut g=LayoutGraph::with_options(&opts);
    let rankdir=match input["dir"].as_str().unwrap(){"LR"=>RankDir::LR,"RL"=>RankDir::RL,"BT"=>RankDir::BT,_=>RankDir::TB};
    g.set_graph(GraphLabel{rankdir,nodesep:40.,ranksep:64.,edgesep:20.,
        #[cfg(feature="md")]
        rankdir_explicit:true,..Default::default()});
    let nodes=input["nodes"].as_array().unwrap();
    let edges=input["edges"].as_array().unwrap();
    let groups=input["groups"].as_array().unwrap();
    for n in nodes.iter().chain(groups){
        let id=n["id"].as_str().unwrap();
        let label=NodeLabel{width:n["width"].as_f64().unwrap_or(0.),height:n["height"].as_f64().unwrap_or(0.),..Default::default()};
        #[cfg(feature="du")]
        g.set_node(id,label);
        #[cfg(feature="md")]
        g.set_node(id,Some(label));
    }
    for gr in groups{
        let id=gr["id"].as_str().unwrap();
        for m in gr["members"].as_array().unwrap(){
            #[cfg(feature="du")]
            g.set_parent(m.as_str().unwrap(),id);
            #[cfg(feature="md")]
            g.set_parent(m.as_str().unwrap(),Some(id));
        }
    }
    for e in edges{
        let (a,b,k)=(e["a"].as_str().unwrap(),e["b"].as_str().unwrap(),e["id"].as_str());
        let label=EdgeLabel{weight:1.,width:e["width"].as_f64().unwrap(),height:e["height"].as_f64().unwrap(),labeloffset:10.,
            #[cfg(feature="du")]
            labelpos:LabelPos::R,
            #[cfg(feature="md")]
            labelpos:LabelPos::Right,..Default::default()};
        #[cfg(feature="du")]
        g.set_edge_named(a,b,k,Some(label));
        #[cfg(feature="md")]
        g.set_edge(a,b,Some(label),k);
    }
    #[cfg(feature="du")]
    layout(&mut g).unwrap();
    #[cfg(feature="md")]
    layout(&mut g);
    let boxes:Vec<_>=nodes.iter().chain(groups).map(|n|{
        let z=g.node(n["id"].as_str().unwrap()).unwrap();json!([z.x,z.y,z.width,z.height])
    }).collect();
    let routes:Vec<_>=edges.iter().map(|e|{
        let z=g.edge(e["a"].as_str().unwrap(),e["b"].as_str().unwrap(),e["id"].as_str()).unwrap();
        json!([z.x,z.y,z.points.iter().map(|p|[p.x,p.y]).collect::<Vec<_>>()])
    }).collect();
    json!([boxes,routes])
}
pub fn run(bytes:&[u8])->Vec<u8>{
    serde_json::to_vec(&solve(&serde_json::from_slice(bytes).unwrap())).unwrap()
}
#[cfg(target_arch="wasm32")]
mod abi{
    #[unsafe(no_mangle)]
    pub extern "C" fn alloc(n:usize)->*mut u8{Box::into_raw(vec![0u8;n].into_boxed_slice()) as *mut u8}
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn release(ptr:*mut u8,n:usize){
        drop(unsafe{Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr,n))});
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn process(ptr:*mut u8,n:usize)->u64{
        let input=unsafe{std::slice::from_raw_parts(ptr,n)};
        let output=super::run(input).into_boxed_slice();
        let len=output.len();
        ((len as u64)<<32)|(Box::into_raw(output) as *mut u8 as u64)
    }
}
