// Trusted fixture wire only. Never accept external learned facts.
#include <algorithm>
#include <csignal>
#include <cstdlib>
#include <iostream>
#include <sstream>
#include <string>
#include <unistd.h>
#include <vector>
using namespace std;
using Row = vector<int>;
using DB = vector<Row>;
using Frame = vector<DB>; // original rows, then private consequences
using Stack = vector<Frame>;
static volatile sig_atomic_t delivered;
static sigset_t waiting;
static void handler(int signo) { delivered = signo; }

template<class T> ostream& operator<<(ostream& out, const vector<T>& xs) {
    out << '[';
    bool first=true;
    for (auto& x:xs) {
        if (!first) out << ',';
        first=false;
        out << x;
    }
    return out << ']';
}

struct Cancel {};
struct Request {
    string cut;
    DB events;
    int receipt=0;
    void checkpoint(const string& phase, const Stack& proposed, const DB& work) {
        if (phase!=cut || receipt) return;
        delivered=0;
        cout << "{\"pid\":" << getpid() << ",\"pause\":\"" << phase
             << "\",\"prefix\":" << events << ",\"private\":" << proposed
             << ",\"work\":" << work << "}" << endl;
        // Both signals are masked until sigsuspend atomically unmasks them.
        while (!delivered) sigsuspend(&waiting);
        receipt=delivered;
        if (receipt==SIGUSR1) throw Cancel{};
    }
};

// Events 1=decision, 2=unit, 3=conflict, 4=resolution, 5=learn.
// A resolution retains the exact resolvent, including the empty one.
bool solve(Stack& next, const DB& assumptions, Request& req, Row& answer) {
    DB db;
    for (auto& frame:next) for (auto& rows:frame)
        db.insert(db.end(),rows.begin(),rows.end());
    db.insert(db.end(),assumptions.begin(),assumptions.end());
    size_t start=db.size();
    for (;;) {
        int values[8]={}, reasons[8]={};
        Row trail;
        int conflict=-1;
        for (;;) {
            int unit=0, reason=-1;
            for (int i=0;i<int(db.size());++i) {
                int open=0, last=0;
                bool satisfied=false;
                for (int lit:db[i]) {
                    int value=values[abs(lit)];
                    if (value==lit) satisfied=true;
                    if (!value) { ++open; last=lit; }
                }
                if (satisfied) continue;
                if (!open) { conflict=i; break; }
                if (open==1) { unit=last; reason=i; break; }
            }
            if (conflict>=0) break;
            if (!unit) {
                for (int i=1;i<=7;++i) if (!values[i]) { unit=-i; break; }
                if (!unit) {
                    answer.assign(values+1,values+8);
                    return true;
                }
            }
            req.events.push_back({reason<0?1:2,unit,reason});
            values[abs(unit)]=unit;
            reasons[abs(unit)]=reason;
            trail.push_back(unit);
        }
        req.events.push_back({3,conflict});
        Row clause=db[conflict];
        bool started=false;
        for (auto it=trail.rbegin();it!=trail.rend();++it) {
            int v=*it, index=reasons[abs(v)];
            auto pos=find(clause.begin(),clause.end(),-v);
            if (index<0 || pos==clause.end()) continue;
            if (started && db.size()>start)
                req.checkpoint("analysis",next,db);
            clause.erase(pos);
            for (int x:db[index])
                if (x!=v && find(clause.begin(),clause.end(),x)==clause.end())
                    clause.push_back(x);
            Row event={4,v,index};
            event.insert(event.end(),clause.begin(),clause.end());
            req.events.push_back(event);
            started=true;
        }
        Row learned={5};
        learned.insert(learned.end(),clause.begin(),clause.end());
        req.events.push_back(learned);
        db.push_back(clause);
        if (assumptions.empty()) next.back()[1].push_back(clause);
        if (clause.empty()) return false;
    }
}

int main() {
    sigset_t blocked;
    sigemptyset(&blocked);
    sigaddset(&blocked,SIGUSR1);
    sigaddset(&blocked,SIGUSR2);
    if (sigprocmask(SIG_BLOCK,&blocked,&waiting)) return 2;
    sigdelset(&waiting,SIGUSR1);
    sigdelset(&waiting,SIGUSR2);
    struct sigaction sa{};
    sa.sa_handler=handler;
    sigemptyset(&sa.sa_mask);
    if (sigaction(SIGUSR1,&sa,nullptr)||sigaction(SIGUSR2,&sa,nullptr)) return 3;
    Stack current;
    string line;
    while (getline(cin,line)) {
        istringstream in(line);
        string op,cut;
        int count;
        if (!(in>>op>>cut>>count) || count<0) return 4;
        DB rows(count);
        for (auto& row:rows) {
            int x;
            for (;;) {
                if (!(in>>x)||x>7||x< -7) return 5;
                if (!x) break;
                row.push_back(x);
            }
        }
        Request req{cut,{}};
        Stack next=current;
        Row model;
        string status="OK";
        try {
            if (op=="push") next.push_back({rows,{}});
            else if (op=="pop" && next.size()>1) {
                next.pop_back();
                req.checkpoint("pop",next,{});
            } else if (op=="solve" && !next.empty()) {
                bool sat=solve(next,rows,req,model);
                if (!rows.empty()) {
                    rows.clear();
                    req.checkpoint("discharge",next,rows);
                }
                status=sat?"SAT":"UNSAT";
            } else return 6;
            current.swap(next);
        } catch (Cancel&) {
            model.clear();
            status="CANCELLED";
        }
        cout << "{\"pid\":" << getpid() << ",\"signal\":" << req.receipt
             << ",\"status\":\"" << status << "\",\"model\":" << model
             << ",\"events\":" << req.events << ",\"state\":" << current << "}" << endl;
    }
}
