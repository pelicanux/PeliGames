import editorData from "../../config/mangohudEditor.json";
import type { MangoHudSettings } from "../../services/mangohud";
import {HUD_BLOCKS,hudOrder,placeHudBlock} from "./mangoHudLayout";
type Item = [string,string,string?];
export const MANGO_GROUPS: {id:string;title:string;color:string;blocks:string[];items:Item[]}[] = editorData.GROUPS as {id:string;title:string;color:string;blocks:string[];items:Item[]}[];
export function orderedMangoGroups(settings:MangoHudSettings){
 const order=hudOrder(settings);
 return [...MANGO_GROUPS].sort((a,b)=>Math.min(...a.blocks.map(id=>order.indexOf(id)))-Math.min(...b.blocks.map(id=>order.indexOf(id))));
}
export function placeMangoGroup(settings:MangoHudSettings,from:string,to:string):string {
 const groups=orderedMangoGroups(settings),i=groups.findIndex(g=>g.id===from),j=groups.findIndex(g=>g.id===to);
 if(i<0||j<0||i===j)return hudOrder(settings).join(",");
 const [moved]=groups.splice(i,1);groups.splice(j,0,moved);
 const order=hudOrder(settings);
 return groups.flatMap(group=>order.filter(id=>group.blocks.includes(id))).join(",");
}
const blockFor=(key:string)=>HUD_BLOCKS.find(b=>b.keys.includes(key))?.id;
// Secondary sensors share a fixed native row; only its anchor is movable.
export const movableMangoItem=(key:string)=>["fps","frame_timing","fps_metrics","gpu_stats","vram","cpu_stats","core_load","ram","resolution","time","wine","gamemode","battery"].includes(key);
export function orderedMangoItems(settings:MangoHudSettings,items:Item[]):Item[]{
 const order=hudOrder(settings);
 return [...items].sort((a,b)=>order.indexOf(blockFor(a[0])||"")-order.indexOf(blockFor(b[0])||""));
}
export function placeMangoItem(settings:MangoHudSettings,from:string,to:string):string {
 const a=blockFor(from),b=blockFor(to);
 return a&&b ? placeHudBlock(settings,a,b) : hudOrder(settings).join(",");
}
